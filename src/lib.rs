//! Brazilian CEP (postal code) lookup for Laravel for Rust: BrasilAPI → ViaCEP → AwesomeAPI
//! fallback chain, sanitized input and a per-process cache with optional TTL.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::PendingRequest;
use serde_json::Value;

/// Package config, read from `CEP_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CepConfig {
    /// `CEP_TIMEOUT` (seconds per provider), default 5.
    pub timeout: Duration,
    /// `CEP_CACHE_TTL` (seconds); unset = cached forever.
    pub cache_ttl: Option<Duration>,
}

impl Default for CepConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(5),
            cache_ttl: None,
        }
    }
}

/// A resolved address. `cep` is empty when nothing was found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Address {
    pub cep: String,
    pub state: String,
    pub city: String,
    pub neighborhood: String,
    pub street: String,
}

impl Address {
    #[must_use]
    pub fn found(&self) -> bool {
        !self.cep.is_empty()
    }
}

/// Digits only, left-padded to 8; `None` unless that gives exactly 8 digits.
#[must_use]
pub fn sanitize(cep: &str) -> Option<String> {
    let cleaned: String = cep
        .chars()
        .filter(|c| !matches!(c, '.' | '-' | '/' | '(' | ')' | ' '))
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let padded: String = format!("{cleaned:0>8}").chars().take(8).collect();
    (padded.len() == 8 && padded.bytes().all(|b| b.is_ascii_digit())).then_some(padded)
}

type Mapper = fn(&Value) -> Option<Address>;

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}

/// Providers in fallback order: URL builder + response mapper.
const PROVIDERS: [(&str, Mapper); 3] = [
    ("https://brasilapi.com.br/api/cep/v1/{cep}", |r| {
        Some(Address {
            state: r["state"].as_str()?.to_owned(),
            city: r["city"].as_str()?.to_owned(),
            neighborhood: text(r, "neighborhood"),
            street: text(r, "street"),
            ..Address::default()
        })
    }),
    ("https://viacep.com.br/ws/{cep}/json/", |r| {
        Some(Address {
            state: r["uf"].as_str()?.to_owned(),
            city: r["localidade"].as_str()?.to_owned(),
            neighborhood: text(r, "bairro"),
            street: text(r, "logradouro"),
            ..Address::default()
        })
    }),
    ("https://cep.awesomeapi.com.br/json/{cep}", |r| {
        Some(Address {
            state: r["state"].as_str()?.to_owned(),
            city: r["city"].as_str()?.to_owned(),
            neighborhood: text(r, "district"),
            street: text(r, "address"),
            ..Address::default()
        })
    }),
];

/// CEP lookup service.
#[derive(Debug, Clone, Default)]
pub struct Cep {
    config: CepConfig,
    // ponytail: per-process cache instead of the PHP package's `cep` table.
    cache: Arc<Mutex<HashMap<String, (Address, Instant)>>>,
}

impl Cep {
    #[must_use]
    pub fn new(config: CepConfig) -> Self {
        Self {
            config,
            cache: Arc::default(),
        }
    }

    /// The address for a CEP (any formatting), or an empty [`Address`] when no provider knows it.
    pub async fn find(&self, cep: &str) -> Address {
        let Some(cep) = sanitize(cep) else {
            return Address::default();
        };
        if let Some((address, at)) = self.cache.lock().ok().and_then(|c| c.get(&cep).cloned())
            && self.config.cache_ttl.is_none_or(|ttl| at.elapsed() < ttl)
        {
            return address;
        }
        for (url, map) in PROVIDERS {
            let Ok(response) = PendingRequest::new()
                .timeout(self.config.timeout)
                .accept_json()
                .get(url.replace("{cep}", &cep))
                .send()
                .await
            else {
                continue;
            };
            let body: Value = response.json().unwrap_or(Value::Null);
            if body["cep"].as_str().is_none_or(str::is_empty) {
                continue;
            }
            if let Some(mut address) = map(&body) {
                address.cep.clone_from(&cep);
                if let Ok(mut cache) = self.cache.lock() {
                    cache.insert(cep, (address.clone(), Instant::now()));
                }
                return address;
            }
        }
        Address::default()
    }

    /// Whether the CEP resolves to an address.
    pub async fn check(&self, cep: &str) -> bool {
        self.find(cep).await.found()
    }
}

/// Reads `CEP_*` env vars and registers a shared [`Cep`].
pub struct CepServiceProvider;

impl ServiceProvider for CepServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = CepConfig::default();
        config.set(CepConfig {
            timeout: env
                .get::<u64>("CEP_TIMEOUT")
                .map_or(defaults.timeout, Duration::from_secs),
            cache_ttl: env.get::<u64>("CEP_CACHE_TTL").map(Duration::from_secs),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<CepConfig>().clone();
        app.instance(Cep::new(config));
    }
}
