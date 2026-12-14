use super::*;

#[test]
fn pem_and_certificates_are_masked() {
    let cases = [
        (
            "-----BEGIN RSA PRIVATE KEY-----\nMIIE\n-----END RSA PRIVATE KEY----- fin",
            "<hidden pem> fin",
        ),
        (
            "-----BEGIN OPENSSH PRIVATE KEY-----\nabcd\n-----END OPENSSH PRIVATE KEY-----",
            "<hidden pem>",
        ),
        (
            "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----",
            "<hidden pem>",
        ),
        (
            "-----BEGIN PGP PRIVATE KEY BLOCK-----\ntruncated",
            "<hidden pem>",
        ),
    ];
    for (input, want) in cases {
        assert_eq!(redact(input), want, "{input}");
    }
}

#[test]
fn known_keys_tokens_and_urls_are_masked() {
    let cases = [
        ("usá sk-ant-api03-AbCdEfGhIjKlMnOp1234", "usá <hidden key>"),
        ("stripe sk_live_0123456789abcdefghij", "stripe <hidden key>"),
        ("hook whsec_0123456789abcdefghij", "hook <hidden key>"),
        (
            "token ghp_0123456789abcdefghijABCDEFGHIJ",
            "token <hidden key>",
        ),
        ("pat github_pat_0123456789abcdefghij_XY", "pat <hidden key>"),
        ("gitlab glpat-0123456789abcdefgh", "gitlab <hidden key>"),
        ("slack xoxb-1234567890-abcdef", "slack <hidden key>"),
        (
            "aws AKIAIOSFODNN7EXAMPLE y ASIAIOSFODNN7EXAMPLE",
            "aws <hidden key> y <hidden key>",
        ),
        (
            "google AIzaSyD-0123456789abcdefghijABCDEFGHIJK",
            "google <hidden key>",
        ),
        ("hf hf_0123456789abcdefghij", "hf <hidden key>"),
        (
            "groq gsk_0123456789abcdefghijABCDEF y nvapi-0123456789abcdefghij_-AB",
            "groq <hidden key> y <hidden key>",
        ),
        ("sg SG.0123456789abcdef.0123456789abcdef", "sg <hidden key>"),
        ("npm npm_0123456789abcdefghij", "npm <hidden key>"),
        ("pypi pypi-0123456789abcdefghij", "pypi <hidden key>"),
        (
            "jwt eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjMifQ.c2lnbmF0dXJl.",
            "jwt <hidden token>.",
        ),
        (
            "Authorization: Bearer abcdefghijklmnop12345",
            "Authorization: Bearer <hidden token>",
        ),
        (
            "Authorization: Basic dXNlcjpwYXNzMTIzNDU=",
            "Authorization: Basic <hidden key>",
        ),
        (
            "postgres://app:p@ss:w0rd@db.local:5432/x",
            "postgres://app:<hidden password>@db.local:5432/x",
        ),
    ];
    for (input, want) in cases {
        assert_eq!(redact(input), want, "{input}");
    }
}

#[test]
fn cards_with_luhn_iin_and_post_card_tail_are_masked() {
    let cases = [
        // Visa 16 con guiones, espacios y pegada
        (
            "pagá con 4111-1111-1111-1111 hoy",
            "pagá con <hidden card> hoy",
        ),
        ("visa 4111 1111 1111 1111", "visa <hidden card>"),
        ("visa 4111111111111111", "visa <hidden card>"),
        // Mastercard y Amex
        ("mc 5500 0000 0000 0004", "mc <hidden card>"),
        ("mc2 2223-0000-4840-0011", "mc2 <hidden card>"),
        ("amex 3782-822463-10005", "amex <hidden card>"),
        // Cola inmediata: vencimiento + CVV/PIN
        (
            "4111-1111-1111-1111 08/28 456",
            "<hidden card> <hidden card> <hidden card>",
        ),
        (
            "4111 1111 1111 1111\npin 1234",
            "<hidden card>\npin <hidden card>",
        ),
        (
            "4111-1111-1111-1111 vto 12/2029 cod 789",
            "<hidden card> vto <hidden card> cod <hidden card>",
        ),
        // CVV explícito suelto
        (
            "cvv: 123 y CVC=4567 y cvv es 999",
            "cvv: <hidden card> y CVC=<hidden card> y cvv es <hidden card>",
        ),
    ];
    for (input, want) in cases {
        assert_eq!(redact(input), want, "{input}");
    }
}

#[test]
fn invalid_cards_and_unrelated_numbers_are_untouched() {
    let cases = [
        // Falla Luhn
        "4111-1111-1111-1112",
        // Pasa Luhn pero sin prefijo IIN de tarjeta
        "1234567890123452",
        // Timestamp, puerto y fecha sin tarjeta delante
        "timestamp 1734185400000 puerto 8080 status 200 fecha 12/2026",
    ];
    for input in cases {
        assert_eq!(redact(input), input, "{input}");
    }
}

#[test]
fn bank_accounts_with_valid_checksum_are_masked() {
    // CBU válido: bloque 1 = 2850590 -> suma = 2*7+8*1+5*3+0*9+5*7+9*1+0*3 = 81 -> dv = 9
    // bloque 2 = 4009041813520 -> suma = 4*3+0*9+0*7+9*1+0*3+4*9+1*7+8*1+1*3+3*9+5*7+2*1+0*3 = 139 -> dv = 1
    assert_eq!(
        redact("mi cuenta 2850590940090418135201"),
        "mi cuenta <hidden data>"
    );
    // CBU inválido (último dígito alterado)
    assert_eq!(
        redact("numero 2850590940090418135202"),
        "numero 2850590940090418135202"
    );
    // IBAN válido (Alemania y España)
    assert_eq!(
        redact("iban DE89 3704 0044 0532 0130 00 listo"),
        "iban <hidden data> listo"
    );
    assert_eq!(
        redact("iban ES9121000418450200051332"),
        "iban <hidden data>"
    );
    // IBAN inválido
    assert_eq!(
        redact("iban DE89 3704 0044 0532 0130 01"),
        "iban DE89 3704 0044 0532 0130 01"
    );
}

#[test]
fn assignments_and_connection_strings_are_masked() {
    let cases = [
        ("OPENAI_API_KEY=abc123def456", "OPENAI_API_KEY=<hidden key>"),
        (r#""apiKey": "secretVal123""#, r#""apiKey": "<hidden key>""#),
        (
            r#"password: "hunter22""#,
            r#"password: "<hidden password>""#,
        ),
        (
            r#"client_secret = "xyz987654""#,
            r#"client_secret = "<hidden secret>""#,
        ),
        (
            "Server=x;Password=MiPass123!;Database=y",
            "Server=x;Password=<hidden password>;Database=y",
        ),
    ];
    for (input, want) in cases {
        assert_eq!(redact(input), want, "{input}");
    }
}

#[test]
fn natural_phrases_with_immediate_adjacency_are_masked() {
    let cases = [
        (
            "mi contraseña es '123 papas fritas'",
            "mi contraseña es '<hidden password>'",
        ),
        (
            r#"mi cvu es "000099998888""#,
            r#"mi cvu es "<hidden data>""#,
        ),
        ("mi clave es Ab3$x9!k.", "mi clave es <hidden password>."),
        ("el pin es 4829", "el pin es <hidden card>"),
    ];
    for (input, want) in cases {
        assert_eq!(redact(input), want, "{input}");
    }
}

#[test]
fn high_entropy_standalone_secret_is_masked() {
    let secret = "9fK2mP8xQ4vL7nR1tW6yB3cD5eG0hJ8kM2pS4uV";
    assert_eq!(
        redact(&format!("pegado {secret} aca")),
        "pegado <hidden data> aca"
    );
}

#[test]
fn technical_identifiers_guids_hashes_and_plain_text_are_untouched() {
    let cases = [
        // Caso explícito: mencionar password lejos de un GUID no debe tapar el GUID
        "el otro día estuve poniendo el password de mi servidor, y resulta que habia un guid que jodia y tiraba error no se porque es el guid 550e8400-e29b-41d4-a716-446655440000",
        "Decidimos usar la key del almacén seguro; el token se pide en el Manager.",
        "la clave es usar SQLite",
        "mirá http://localhost:8080/ruta y https://a.dev/x?u=a@b",
        // Placeholders y referencias a variables de entorno
        r#"API_KEY=$MY_API_KEY SECRET=${VAULT_SECRET} password: null token: "" api_key: "<tu_clave>""#,
        // Claves técnicas de esquema
        r#"primary_key = "user_id_123456" foreign_key: "orders_pk_99" cache_key = "session_v2_abc""#,
        // Commit hashes SHA-1 y SHA-256
        "commit e3b0c44298fc1c149afbf4c8996fb92427ae41e4 y sha256 e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        // UUID suelto
        "id 550e8400-e29b-41d4-a716-446655440000",
        // Identificadores largos de código
        "VeryLongFactoryBuilderImplementationName y SOME_VERY_LONG_CONFIGURATION_CONSTANT_NAME",
        // Rutas largas
        r"crates/unicorn-core/src/memory/sessions/redact.rs y C:\Users\Dev\Projects\unicorn\target\debug\unicorn.exe",
    ];
    for input in cases {
        assert_eq!(redact(input), input, "{input}");
    }
}

#[test]
fn redact_is_idempotent() {
    let samples = [
        "usá sk-ant-api03-AbCdEfGhIjKlMnOp1234",
        "4111-1111-1111-1111 08/28 456",
        "mi contraseña es '123 papas fritas'",
        "postgres://app:p@ss:w0rd@db.local:5432/x",
        "Authorization: Bearer abcdefghijklmnop12345",
        "9fK2mP8xQ4vL7nR1tW6yB3cD5eG0hJ8kM2pS4uV",
        "OPENAI_API_KEY=abc123def456",
    ];
    for s in samples {
        let once = redact(s);
        let twice = redact(&once);
        assert_eq!(once, twice, "{s}");
    }
}

/// Lo mismo, suelto y en medio de una frase: un secreto casi nunca se pega solo.
fn in_context(secret: &str, masked: &str) {
    for (before, after) in [
        ("", ""),
        ("usá esto: ", ""),
        ("nota: ", " y seguimos"),
        ("En la config (", ") quedó así."),
        ("primero\n", "\nListo, OK"),
    ] {
        let input = format!("{before}{secret}{after}");
        assert_eq!(
            redact(&input),
            format!("{before}{masked}{after}"),
            "{input}"
        );
    }
}

#[test]
fn secrets_inside_a_sentence_are_masked() {
    for (secret, masked) in [
        ("OPENAI_API_KEY=abc123def456", "OPENAI_API_KEY=<hidden key>"),
        ("DB_PASSWORD=hunter2222", "DB_PASSWORD=<hidden password>"),
        ("DB_PASS=hunter2222", "DB_PASS=<hidden password>"),
        ("password: perrito", "password: <hidden password>"),
        ("password=$uper5ecret", "password=<hidden password>"),
        ("key=abc123def456", "key=<hidden key>"),
        (
            "CLIENT_SECRET=supersecreto",
            "CLIENT_SECRET=<hidden secret>",
        ),
        (
            "https://api.x.com/v1?api_key=abc123def456",
            "https://api.x.com/v1?api_key=<hidden key>",
        ),
        (
            "AWS_SECRET_ACCESS_KEY=wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            "AWS_SECRET_ACCESS_KEY=<hidden key>",
        ),
        (
            r#"const TOKEN: &str = "abcdef123456""#,
            r#"const TOKEN: &str = "<hidden token>""#,
        ),
        ("iban DE89 3704 0044 0532 0130 00", "iban <hidden data>"),
        ("cvv: \"123\"", "cvv: \"<hidden card>\""),
        ("contraseña: hunter2222", "contraseña: <hidden password>"),
        ("password hunter2222", "password <hidden password>"),
        ("pass: hunter2222", "pass: <hidden secret>"),
        (
            "Authorization: Token 9944b09199c62bcf9418ad846dd0e4bb",
            "Authorization: Token <hidden token>",
        ),
        ("token abc123XYZ789", "token <hidden token>"),
        (
            "la contraseña del server es hunter2222",
            "la contraseña del server es <hidden password>",
        ),
        (
            "curl --password hunter2222",
            "curl --password <hidden password>",
        ),
        (
            "<password>hunter2222</password>",
            "<password><hidden password></password>",
        ),
    ] {
        in_context(secret, masked);
    }
    for after in ["EUR", "OK", "Listo"] {
        assert_eq!(
            redact(&format!("iban DE89 3704 0044 0532 0130 00 {after}")),
            format!("iban <hidden data> {after}")
        );
    }
}

#[test]
fn code_counters_paths_and_prose_are_untouched() {
    for input in [
        // tipos, llamadas y campos
        "fn login(token: String, password: &str)",
        "interface A { password: string; token: string; apiKey: string }",
        "key: Option<String>, secrets: Vec<u8>",
        "let token = next_token();",
        "let run_pass = |terms: &[Term]| terms.len();",
        "let key = Key::from(x);",
        "api_key: config.api_key, secret = manager.load()",
        "login(password=user_password, token=token)",
        // cantidades y datos sobre el secreto
        "max_tokens = 128000 y answer_content_tokens: 300000",
        "token_count: 128000, password_length: 123456, password_file: credenciales1",
        "gastó token 128000",
        // rutas
        "clave: src/main.rs, la clave es utf-8/base64, key: docs/guia2.md",
        // prosa
        "token: necesario para entrar; cookie: deshabilitada",
        "la contraseña es inválida y el token es obligatorio!",
        "password manager, token JWT256, clave sha256, password de prueba",
        "la clave es \"recall.points\" y la clave `search.exclude`",
        "token v0.5.16, clave paso-3, el secreto es 2026-12-14",
        "basic configuration of the server, bearer authentication_required here",
        "tokenizer: sentencepiece2, hotkey: ctrl+k12",
        "key: ArrowDown, key: \"settings\"",
        "poniendo el password 550e8400-e29b-41d4-a716-446655440000",
        "el token e3b0c44298fc1c149afbf4c8996fb92427ae41e4",
        "password: $DB_PASSWORD, token: ${TOKEN}, secret: $env:SECRET_2, key=%API_KEY%",
    ] {
        assert_eq!(redact(input), input);
    }
}

#[test]
fn a_pem_header_in_a_sentence_keeps_the_rest_of_the_message() {
    let prose = "el header -----BEGIN PRIVATE KEY----- se detecta. Quedó decidido usar Go.";
    assert_eq!(redact(prose), prose);
    let body = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcw";
    assert_eq!(
        redact(&format!(
            "-----BEGIN PRIVATE KEY-----\n{body}\n{body}\nse cortó ahí"
        )),
        "<hidden pem>se cortó ahí"
    );
    assert_eq!(
        redact(&format!("-----BEGIN PRIVATE KEY-----{body} y sigue")),
        "<hidden pem> y sigue"
    );
}

#[test]
fn years_and_amounts_after_a_card_are_untouched() {
    assert_eq!(
        redact("4111-1111-1111-1111 fue en 2026 con 1200 tokens"),
        "<hidden card> fue en 2026 con 1200 tokens"
    );
    assert_eq!(
        redact("4111-1111-1111-1111 y el código 456"),
        "<hidden card> y el código <hidden card>"
    );
}

#[test]
fn code_and_markdown_without_spaces_are_not_random_keys() {
    for input in [
        "[04 Idioma: raíces](04-idioma-documento.md) | [x](2026-12-14_informe-final-v2.md)",
        r#"echo '{"tool_name":"WebSearch","tool_input":{"query":"rust"}}'"#,
        "config::tests::memory_budget_defaults_to_300_and_accepts_1025",
        "candidates[0].content.parts[].text;groundingMetadata.groundingChunks[0].web",
        "unicorn rg|grep|find|ls|Select-String|Get-ChildItem",
        "guarda las asignaciones `password=`, `token` y `Bearer …`",
        "clave = xxh3-128 del JSON; pass: 12 tests",
        "la corrida 2026-12-10_01-25-55Z_opencode_deepseek-v4.1-flash-free_4qrzkkag (ok)",
        "ver 12a4b6_Reporte-Final3x7_opencode-v4.1_s05xs12h.md",
    ] {
        assert_eq!(redact(input), input);
    }
    // la clave se tapa sola: lo que la rodea sigue a la vista
    let key = "Zx9Kq2Lm7Pw4Rt8Vb3Nc6Hd1Jf5Gs0Ya";
    assert_eq!(
        redact(&format!("{{\"valor\":\"{key}\",\"otro\":1}}")),
        "{\"valor\":\"<hidden data>\",\"otro\":1}"
    );
}
