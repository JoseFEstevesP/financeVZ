use dioxus::prelude::*;

#[cfg(feature = "self-update")]
use crate::views::update::Update;
use crate::{
    bridge,
    state::{AppState, View},
};

#[derive(Props, Clone, PartialEq)]
pub struct SettingsProps {
    pub state: Signal<AppState>,
}

fn url_encode_component(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

#[component]
pub fn Settings(props: SettingsProps) -> Element {
    let mut app_state = props.state;
    let mut report_email = use_signal(String::new);
    let mut report_kind = use_signal(|| "error".to_owned());
    let mut report_desc = use_signal(String::new);
    let mut report_feedback = use_signal(|| None::<String>);
    let snapshot = app_state.read();
    let feedback = snapshot.feedback.clone();
    let backup_json = snapshot.import_input.clone();
    let has_pin = snapshot.pin_hash.is_some();
    let biometric_enabled = snapshot.biometric_enabled;
    let setup_pin = snapshot.setup_pin.clone();
    let confirm_pin = snapshot.confirm_pin.clone();
    let pin_input = snapshot.pin_input.clone();
    let pin_error = snapshot.pin_error.clone();
    let text_scale = snapshot.text_scale.clone();
    let current_theme_id = snapshot.theme_id.clone();
    let themes = snapshot.themes.clone();
    let theme_catalog = snapshot.theme_catalog.clone();
    let theme_catalog_status = snapshot.theme_catalog_status.clone();
    let auto_backup_hours = snapshot.auto_backup_hours;
    let auto_backup_status = snapshot.auto_backup_status();
    drop(snapshot);

    let biometric_hint = if has_pin {
        "Guarda tu huella del teléfono para entrar sin escribir el PIN."
    } else {
        "La huella necesita un PIN de respaldo: activa el PIN y luego guarda tu huella."
    };

    #[cfg(feature = "self-update")]
    let update_section = rsx! { Update { state: app_state } };
    #[cfg(not(feature = "self-update"))]
    let update_section = rsx! {
        div { class: "card",
            h3 { "Actualizaciones" }
            p { class: "muted",
                "Esta versión se actualiza desde la tienda donde la instalaste."
            }
        }
    };

    rsx! {
        div { class: "page",
            div { class: "card",
                h3 { "Tema" }
                p { class: "muted",
                    "Elige el estilo visual de la app. Por defecto solo están Oscuro y Claro. Descarga más temas desde la web."
                }
                div { class: "theme-grid",
                    for theme in themes.iter().cloned() {
                        {
                            let id = theme.id.clone();
                            let id_remove = theme.id.clone();
                            let is_active = current_theme_id == theme.id;
                            let is_builtin = theme.builtin;
                            rsx! {
                                div { key: "{theme.id}", class: if is_active { "theme-card active" } else { "theme-card" },
                                    button {
                                        class: "theme-card-main",
                                        onclick: move |_| app_state.write().set_theme(&id),
                                        div { class: "theme-preview",
                                            for color in theme.preview.iter().cloned() {
                                                span { class: "theme-swatch", style: "background:{color};" }
                                            }
                                        }
                                        div { class: "theme-meta",
                                            strong { "{theme.name}" }
                                            small { class: "muted", "{theme.description}" }
                                        }
                                    }
                                    if is_active {
                                        span { class: "theme-badge", "Actual" }
                                    }
                                    if !is_builtin {
                                        button {
                                            class: "theme-remove",
                                            onclick: move |_| app_state.write().remove_installed_theme(&id_remove),
                                            "Quitar"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                h4 { class: "subheading", "Más temas" }
                p { class: "muted",
                    "Descarga temas adicionales desde el catálogo."
                }
                div { class: "row-buttons",
                    button {
                        class: "secondary",
                        onclick: move |_| app_state.write().refresh_theme_catalog(),
                        "Buscar temas"
                    }
                }
                if let Some(status) = theme_catalog_status {
                    p { class: "feedback", "{status}" }
                }
                if !theme_catalog.is_empty() {
                    div { class: "theme-catalog",
                        for entry in theme_catalog.iter().cloned() {
                            {
                                let installed = themes.iter().any(|t| t.id == entry.id);
                                let entry_clone = entry.clone();
                                rsx! {
                                    div { class: "theme-catalog-row",
                                        div { class: "theme-preview small",
                                            for color in entry.preview.iter().cloned() {
                                                span { class: "theme-swatch", style: "background:{color};" }
                                            }
                                        }
                                        div { class: "grow",
                                            strong { "{entry.name}" }
                                            p { class: "muted", "{entry.description}" }
                                        }
                                        if installed {
                                            span { class: "muted", "Instalado" }
                                        } else {
                                            button {
                                                class: "primary small",
                                                onclick: move |_| app_state.write().install_theme_from_catalog(entry_clone.clone()),
                                                "Descargar"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "card",
                h3 { "Historial" }
                p { class: "muted", "Altas, cambios y borrados de gastos, ingresos y pagos." }
                button {
                    class: "secondary wide",
                    onclick: move |_| app_state.write().set_view(View::Activity),
                    "Ver historial de actividad"
                }
            }

            div { class: "card",
                h3 { "Copia de seguridad" }
                p { class: "muted",
                    "Guarda una copia completa (categorías, gastos, ingresos, pagos, tasas y ajustes) en un archivo JSON."
                }
                div { class: "row-buttons",
                    button {
                        class: "primary",
                        onclick: move |_| {
                            if let Some(json) = app_state.write().export_backup_json() {
                                bridge::request_backup_download(&json);
                            }
                        },
                        "Exportar y descargar"
                    }
                }
                label { class: "field-label", "Restaurar desde un archivo .json" }
                label { class: "file-drop",
                    span { class: "file-drop-icon", crate::components::icon::Icon { name: "note", class: "icon" } }
                    span { class: "file-drop-copy",
                        strong { "Elegir copia" }
                        small { class: "muted", "Te mostrará un resumen antes de reemplazar los datos" }
                    }
                    input {
                        id: "backup-file",
                        class: "file-input-native",
                        r#type: "file",
                        accept: "application/json,.json",
                    }
                }
                label { class: "field-label", "O pega el JSON de la copia" }
                textarea {
                    id: "backup-json",
                    class: "text-input backup-json",
                    value: backup_json,
                    rows: "5",
                    oninput: move |event| app_state.write().import_input = event.value(),
                }
                button {
                    class: "secondary spaced",
                    onclick: move |_| {
                        let json = app_state.read().import_input.clone();
                        app_state.write().preview_backup_import(&json);
                    },
                    "Restaurar copia pegada"
                }

                h4 { class: "subheading", "Copia automática" }
                p { class: "muted", "{auto_backup_status}" }
                p { class: "muted",
                    "Se guarda en la carpeta privada de la app y se conservan las últimas 3 copias. Para sacarla, usa «Exportar última copia automática»."
                }
                div { class: "row-buttons",
                    for hours in [6_i64, 12, 24, 48] {
                        button {
                            class: if auto_backup_hours == hours { "chip active" } else { "chip" },
                            onclick: move |_| app_state.write().set_auto_backup_hours(hours),
                            "{hours} h"
                        }
                    }
                }
                div { class: "row-buttons",
                    button {
                        class: "secondary spaced",
                        onclick: move |_| {
                            let json = app_state.write().auto_backup_now();
                            if let Some(json) = json {
                                bridge::request_backup_download(&json);
                            }
                        },
                        "Crear y exportar copia ahora"
                    }
                    button {
                        class: "secondary spaced",
                        onclick: move |_| {
                            if let Some(json) = app_state.write().latest_auto_backup_json() {
                                bridge::request_backup_download(&json);
                            } else {
                                app_state.write().feedback = Some("No hay copia automática para exportar.".into());
                            }
                        },
                        "Exportar última copia automática"
                    }
                }
            }

            div { class: "card",
                h3 { "Seguridad" }
                if has_pin {
                    p { class: "muted", "PIN activado. Se pide al abrir la app." }
                    label { class: "field-label", "PIN actual (para quitarlo)" }
                    input {
                        class: "text-input",
                        value: pin_input,
                        inputmode: "numeric",
                        maxlength: "4",
                        r#type: "password",
                        oninput: move |event| {
                            let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).take(4).collect();
                            app_state.write().pin_input = digits;
                        },
                    }
                    button { class: "secondary spaced", onclick: move |_| app_state.write().remove_pin(),
                        "Quitar PIN"
                    }
                    button { class: "link", onclick: move |_| app_state.write().lock(),
                        "Bloquear ahora"
                    }
                } else {
                    p { class: "muted", "Protege el acceso con un PIN de 4 dígitos." }
                    label { class: "field-label", "Nuevo PIN" }
                    input {
                        class: "text-input",
                        value: setup_pin,
                        inputmode: "numeric",
                        maxlength: "4",
                        r#type: "password",
                        oninput: move |event| {
                            let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).take(4).collect();
                            app_state.write().setup_pin = digits;
                        },
                    }
                    label { class: "field-label", "Repite el PIN" }
                    input {
                        class: "text-input",
                        value: confirm_pin,
                        inputmode: "numeric",
                        maxlength: "4",
                        r#type: "password",
                        oninput: move |event| {
                            let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).take(4).collect();
                            app_state.write().confirm_pin = digits;
                        },
                    }
                    button { class: "primary spaced", onclick: move |_| app_state.write().set_pin(),
                        "Activar PIN"
                    }
                }
                h4 { class: "subheading", "Huella" }
                if biometric_enabled {
                    p { class: "muted spaced",
                        "La huella está guardada. Puedes entrar con ella o con el PIN."
                    }
                    button {
                        class: "secondary spaced",
                        onclick: move |_| app_state.write().remove_biometric(),
                        "Quitar huella"
                    }
                } else {
                    p { class: "muted spaced", "{biometric_hint}" }
                    button {
                        class: "primary spaced",
                        onclick: move |_| app_state.write().request_biometric("enroll"),
                        "Guardar huella"
                    }
                }
                if let Some(error) = pin_error {
                    p { class: "feedback", "{error}" }
                }
            }

            div { class: "card",
                h3 { "Tamaño de texto" }
                div { class: "category-grid two",
                    for (value, label) in [("small", "Pequeño"), ("normal", "Normal"), ("large", "Grande")] {
                        button {
                            class: if text_scale == value { "chip active" } else { "chip" },
                            onclick: move |_| app_state.write().set_text_scale(value),
                            "{label}"
                        }
                    }
                }
            }

            div { class: "card",
                h3 { "Sugerencias y errores" }
                p { class: "muted", "Ayúdanos a mejorar finanzasVZ. Envía un reporte o una sugerencia." }

                label { class: "field-label", "Tu correo" }
                input {
                    class: "text-input",
                    r#type: "email",
                    value: report_email.read().clone(),
                    placeholder: "tucorreo@ejemplo.com",
                    oninput: move |event| report_email.set(event.value()),
                }

                label { class: "field-label", "Tipo" }
                div { class: "category-grid two",
                    button {
                        class: if report_kind.read().as_str() == "error" { "chip active" } else { "chip" },
                        onclick: move |_| report_kind.set("error".to_owned()),
                        "Error"
                    }
                    button {
                        class: if report_kind.read().as_str() == "sugerencia" { "chip active" } else { "chip" },
                        onclick: move |_| report_kind.set("sugerencia".to_owned()),
                        "Sugerencia"
                    }
                }

                label { class: "field-label", "Descripción" }
                textarea {
                    class: "text-input backup-json",
                    rows: "4",
                    value: report_desc.read().clone(),
                    placeholder: "Describe el error o la sugerencia...",
                    oninput: move |event| report_desc.set(event.value()),
                }

                if let Some(msg) = report_feedback.read().clone() {
                    p { class: "feedback", "{msg}" }
                }

                button {
                    class: "primary wide",
                    onclick: move |_| {
                        let email = report_email.read().trim().to_owned();
                        let kind = report_kind.read().clone();
                        let desc = report_desc.read().trim().to_owned();
                        if desc.is_empty() {
                            report_feedback.set(Some("Escribe una descripción.".into()));
                            return;
                        }
                        if !email.is_empty() && (!email.contains('@') || !email.contains('.')) {
                            report_feedback.set(Some("Escribe un correo válido o déjalo vacío.".into()));
                            return;
                        }
                        let kind_label = if kind == "error" { "Error" } else { "Sugerencia" };
                        let version = format!("v{}", crate::platform::local_version().1);
                        let subject = format!("[finanzasVZ {version}] [{kind_label}]");
                        let body = format!(
                            "Tipo: {kind_label}\nCorreo del usuario: {}\nVersión: {version}\n\nDescripción:\n{desc}\n",
                            if email.is_empty() { "(no indicado)" } else { &email }
                        );
                        let url = format!(
                            "mailto:joseesteves199930@gmail.com?subject={}&body={}",
                            url_encode_component(&subject),
                            url_encode_component(&body)
                        );
                        crate::bridge::request_open_url(&url);
                        report_feedback.set(Some(if kind == "error" {
                            "Error reportado y enviado.".into()
                        } else {
                            "Sugerencia enviada.".into()
                        }));
                        report_desc.set(String::new());
                    },
                    "Enviar"
                }
            }

            div { class: "card",
                h3 { "Novedades" }
                p { class: "muted", "Mira qué cambió en esta versión." }
                button {
                    class: "secondary",
                    onclick: move |_| app_state.write().open_whats_new(),
                    "Ver novedades de esta versión"
                }
            }

            {update_section}

            if let Some(message) = feedback {
                p { class: "feedback", "{message}" }
            }
        }
    }
}
