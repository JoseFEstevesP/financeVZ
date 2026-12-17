# AGENTS.md — financeVZ

## Estructura y punto de entrada

- Workspace Rust (edition 2024), tres crates: `finance-core` (dominio), `finance-store` (SQLite + migraciones), `finance-app` (Dioxus 0.7 en WebView Android).
- Entrada host: `crates/finance-app/src/main.rs` → `finance_app::run()` en `src/lib.rs`. `OnceLock<AppState>` se inicializa una vez antes de `dioxus::launch`; vistas en `src/views/`, estilos globales en `STYLES` de `lib.rs`.
- `Dioxus.toml` apunta a `android/AndroidManifest.xml`; paquete `com.joseE.financevz`.
- Los sources reales de Android son `crates/finance-app/android/kotlin/.../MainActivity.kt`, `crates/finance-app/android/res/xml/*` y `brand/android/res`. `dx build` regenera `target/dx/...` y su Gradle: **no edites ese árbol**. Los scripts copian los sources tras el build junto con `scripts/patch-android-gradle.sh` (biometría) y `scripts/install-brand-icon.sh`.

## Comandos de verificación (host)

- Siempre usa `--no-default-features`: `finance-app` define `default = ["desktop", "self-update"]`, que arrastra GTK/WebKit; CI no configura target Android.
- CI (`.github/workflows/ci.yml`): jobs paralelos `fmt` (`cargo fmt --all -- --check`), `clippy` (`cargo check` + `cargo clippy --workspace --all-targets --no-default-features --locked -- -D warnings`), `test` (`cargo test --workspace --no-default-features --locked`) y `audit` (`rustsec/audit-check@v2`, RustSec).
- Un crate/test: `cargo test -p finance-store --no-default-features <filtro>`. Los tests usan `open_in_memory()`, sin servicios externos. Suite actual: 43 pruebas.

## Build Android

- `bash scripts/build.sh [target]` lee `.env` (gitignorado; plantilla `.env.example`). `MODE=dev` → `build-android.sh` (debug); `MODE=prod` → `build-release.sh` (firma con `FINANCEVZ_KEYSTORE_PATH`, `FINANCEVZ_KEYSTORE_PASSWORD`, `FINANCEVZ_KEY_PASSWORD` y `FINANCEVZ_KEY_ALIAS`). Pasar de debug a release obliga a desinstalar la debug.
- Los scripts incrementan `crates/finance-app/android/version-code.txt`, derivan `versionName = 0.1.<code>` y regeneran `updates/update.json` con `sha256`. `updates/` está en `.gitignore`: no edites `update.json` a mano. Los scripts **no** tocan `VERSION`, `CHANGELOG.md` ni `README.md`: sincronízalos a mano en cada release.
- Servir actualizaciones localmente: `python3 scripts/serve-update.sh [puerto]`; en la app se escribe solo la raíz `http://IP:PUERTO` (sin `/update.json`).

## Release y APK Android

- El asset del release en GitHub debe llamarse **`financevz.apk`** (no `app-release.apk`), para coincidir con el `apk` de `updates/update.json`.
- El script `scripts/build-release.sh` ya genera `updates/financevz.apk` con el nombre correcto. Al subirlo a GitHub release, usar ese archivo (no el `app-release.apk` de `target/dx/...`):
    `gh release upload vX.Y.Z updates/financevz.apk --clobber`
  Nunca subir `target/dx/.../app-release.apk` directamente, porque conserva el nombre fuente.
- Si ya se subió con nombre equivocado, eliminarlo y volver a subir:
    `gh release delete-asset vX.Y.Z app-release.apk --yes`
    `gh release upload vX.Y.Z updates/financevz.apk --clobber`
- Flujo de release: `MODE=prod bash scripts/build.sh` (firma e incrementa `version-code.txt` y regenera `updates/update.json`) → sincronizar `VERSION` y `CHANGELOG.md` a mano (los scripts no los tocan) → `git commit` → `git tag -a vX.Y.Z` → `git push --follow-tags` → crear release en GitHub publicado (no borrador) con el asset `financevz.apk`.
- `updates/` está en `.gitignore`: no edites `update.json` a mano ni lo commitees.

## Novedades de la versión (modal "Novedades")

El modal se muestra al iniciar la app cuando la versión cambia (`WHATS_NEW_SEEN_SETTING` ≠ `local_version().1`). Los items se leen de `crate::state::whats_new_items()` en `crates/finance-app/src/state.rs`.

**En cada release, editar `whats_new_items()` con los cambios reales de esa versión:**

```rust
pub fn whats_new_items() -> Vec<String> {
    vec![
        "Novedad 1 de la versión X.Y.Z.".to_owned(),
        "Novedad 2 de la versión X.Y.Z.".to_owned(),
    ]
}
```

La función devuelve `Vec<String>` (cambiada de slice estático en v0.1.101) para que sea fácil editar el texto en cada release. Después de editar, hacer commit y tag normalmente; el modal se mostrará automáticamente al instalar la nueva versión porque `seen_whats_new` será distinto de la versión actual.

## Capa tipo API para control de la app (IA y automatización)

`crates/finance-app/src/state.rs` incluye una capa tipo API que permite operar la app sin manipular campos del estado directamente. Úsala para integrar con IA, scripts o automatización.

### Punto único de entrada: `execute_command`

```rust
pub fn execute_command(&mut self, command: AppCommand) -> Result<String, String>
```

`AppCommand` es un enum con estas variantes:

| Comando | Parámetros | Descripción |
|---------|-----------|-------------|
| `CreateAccount` | `name`, `bank`, `balance_cents`, `currency_code` | Crear cuenta bancaria |
| `CreateExpense` | `name`, `amount_cents`, `category_id`, `note`, `date` (YYYY-MM-DD), `method`, `account_id` | Registrar gasto |
| `CreateIncome` | `name`, `amount_cents`, `category_id`, `note`, `date` (YYYY-MM-DD), `method`, `account_id` | Registrar ingreso |
| `CreatePayment` | `name`, `amount_cents`, `due_day`, `method`, `category_id`, `note` | Crear pago recurrente/deuda |
| `TransferBetweenAccounts` | `from`, `to`, `amount_cents`, `note` | Transferir entre cuentas propias |
| `TopUpCard` | `from_account`, `to_card`, `amount_cents`, `note` | Recargar tarjeta desde cuenta |
| `SetAccountBalance` | `id`, `balance_cents` | Ajustar saldo de cuenta |
| `DeleteAccount` / `DeleteCard` / `DeleteExpense` / `DeleteIncome` / `DeletePayment` | `id` | Eliminar registro |

Ejemplo de uso:
```rust
state.execute_command(AppCommand::CreateExpense {
    name: "Almuerzo".to_owned(),
    amount_cents: 1250,
    category_id: CategoryId::new(1),
    note: Some("trabajo".to_owned()),
    date: "2026-12-17".to_owned(),
    method: MovementMethod::Cash,
    account_id: None,
})?;
```

### Consultas read-only

| Función | Retorna | Descripción |
|---------|---------|-------------|
| `account_count()` | `usize` | Cantidad de cuentas |
| `card_count()` | `usize` | Cantidad de tarjetas |
| `category_count()` | `usize` | Cantidad de categorías |
| `expense_count()` | `usize` | Cantidad de gastos |
| `income_count()` | `usize` | Cantidad de ingresos |
| `payment_count()` | `usize` | Cantidad de pagos recurrentes |
| `account_balance(id)` | `Option<i64>` | Saldo de una cuenta en centavos |
| `list_categories()` | `Vec<(CategoryId, String)>` | Categorías con id y nombre |
| `list_accounts()` | `Vec<(AccountId, String, i64, String)>` | Cuentas con id, nombre, saldo, moneda |

## Migraciones

- `finance-store/src/sqlite.rs` incluye las migraciones con `include_str!` y las registra en `MIGRATIONS`. Una nueva requiere **ambos**: crear `migrations/00NN_*.sql` y registrar `M::up(...)` en el array (actualmente 0001 a 0018).

## Reglas de dominio que se rompen fácil

- Dinero en centavos `i64`, base USD; Bs es solo presentación. Tasa automática de DolarAPI (`promedio`) con respaldo BCV y corrección manual; se consulta al arrancar y se refresca cada 30 min. Si no hay tasa del día, se usa la anterior.
- Formatos: USD `en-US`, Bs `es-VE`; fechas visibles `dd/mm/aaaa`, ISO solo internamente. En el input POS los dígitos son centavos y se formatean al escribir, sin convertir dentro del campo.
- Transferencia entre cuentas propias y recarga cuenta→tarjeta no son gasto; saldo insuficiente → `InsufficientFunds`; origen y destino distintos → `SameAccount`. Quedan en el historial de actividad (`ActivityKind::Transfer`, `ActivityKind::CardTopUp`), no en reportes de gastos.
- Eliminar cuenta/tarjeta no devuelve el saldo a ninguna parte; borra el registro y su saldo.
- PIN de 4 dígitos como SHA-256 (`state::sha256_hex`); huella con `BiometricPrompt` en Kotlin, la app solo persiste `biometric_enabled`. La huella requiere PIN como respaldo obligatorio.
- Iconos: sprite `crates/finance-app/assets/financeVZ-pack.svg`; emojis en seeds y `components/icon.rs` son solo compatibilidad.

## Preferencias de este proyecto

- No usar agentmemory ni guardar memoria nueva para este proyecto.
- Los comandos `sudo` los ejecuta el usuario.
- No hacer commits salvo petición explícita.
