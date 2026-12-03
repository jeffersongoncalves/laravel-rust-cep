![Laravel Rust CEP](banners/laravel-rust-cep.png)

# Laravel Rust CEP

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-cep?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-cep/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-cep/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-cep/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-cep?style=flat-square)](LICENSE.md)

Brazilian CEP (postal code) lookup for [Laravel for Rust](https://laravel.com/rust). It tries BrasilAPI, then ViaCEP, then AwesomeAPI, accepts the CEP in any formatting, and caches results. Built on the framework's HTTP client — `laravel::http::client::fake()` works in your tests.

Rust port of [jeffersongoncalves/laravel-cep](https://github.com/jeffersongoncalves/laravel-cep). The PHP package keeps addresses in a `cep` table; this crate caches them in process memory.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-cep = { git = "https://github.com/jeffersongoncalves/laravel-rust-cep" }
```

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_rust_cep::CepServiceProvider);
    })
```

## Configuration

| Env | Default | Meaning |
|---|---|---|
| `CEP_TIMEOUT` | `5` | Seconds per provider |
| `CEP_CACHE_TTL` | — | Seconds; unset = cached for the life of the process |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_cep::{Cep, sanitize};

async fn address(cep: Inject<Cep>) {
    let address = cep.find("01310-100").await;
    if address.found() {
        // address.cep == "01310100", state "SP", city "São Paulo",
        // neighborhood "Bela Vista", street "Avenida Paulista"
    }
    cep.check("01310100").await; // bool
}

assert_eq!(sanitize("1310-100").as_deref(), Some("01310100"));
```

`find` returns an empty `Address` (with `found() == false`) for invalid input or when no provider knows the CEP. A failing provider just moves on to the next one.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
