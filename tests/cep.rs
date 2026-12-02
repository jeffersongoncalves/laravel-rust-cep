use laravel::Application;
use laravel::config::Env;
use laravel::http::client;
use laravel_rust_cep::{Address, Cep, sanitize};
use serde_json::json;

#[test]
fn sanitizes() {
    assert_eq!(sanitize("01310-100").as_deref(), Some("01310100"));
    assert_eq!(sanitize("1310100").as_deref(), Some("01310100"));
    assert_eq!(sanitize("01.310-100 ").as_deref(), Some("01310100"));
    assert_eq!(sanitize("abc"), None);
    assert_eq!(sanitize(""), None);
}

#[tokio::test]
async fn falls_back_between_providers_and_caches() {
    Application::configure()
        .replace_env(Env::default())
        .create()
        .scope(async || {
            let http = client::fake()
                .with("https://brasilapi.com.br/*", client::response().status(404).json(json!({ "message": "not found" })))
                .with(
                    "https://viacep.com.br/ws/01310100/json/",
                    json!({ "cep": "01310-100", "uf": "SP", "localidade": "São Paulo", "bairro": "Bela Vista", "logradouro": "Avenida Paulista" }),
                )
                .with("https://viacep.com.br/ws/99999999/json/", json!({ "erro": true }))
                .with("https://cep.awesomeapi.com.br/*", client::response().status(404));
            let cep = Cep::default();

            let address = cep.find("01310-100").await;
            assert_eq!(
                address,
                Address {
                    cep: "01310100".into(),
                    state: "SP".into(),
                    city: "São Paulo".into(),
                    neighborhood: "Bela Vista".into(),
                    street: "Avenida Paulista".into(),
                }
            );
            assert!(cep.check("01310100").await);
            assert!(!cep.check("99999-999").await);
            assert!(!cep.find("invalid").await.found());

            // 2 providers for the hit (cached after), 3 for the miss.
            assert_eq!(http.sent().len(), 5);
        })
        .await;
}
