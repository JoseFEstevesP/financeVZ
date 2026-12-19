use crate::Icon;
use dioxus::prelude::*;

/// Un destino del menú «Más»: etiqueta, icono, descripción corta y vista.
pub type SheetItem = (&'static str, &'static str, &'static str, crate::state::View);

/// Una sección del menú «Más»: título y sus destinos.
pub type SheetSection = (&'static str, Vec<SheetItem>);

/// Props del panel inferior «Más».
#[derive(Props, Clone, PartialEq)]
pub struct MoreSheetProps {
    pub is_open: bool,
    pub on_toggle: EventHandler<bool>,
    pub navigate: EventHandler<crate::state::View>,
    pub sections: Vec<SheetSection>,
}

/// Panel inferior deslizante con los destinos agrupados por secciones.
#[component]
pub fn MoreSheet(props: MoreSheetProps) -> Element {
    let MoreSheetProps {
        is_open,
        on_toggle,
        navigate,
        sections,
    } = props;

    rsx! {
        // Fondo oscuro que cierra el panel al tocarlo
        div {
            class: if is_open { "sheet-overlay open" } else { "sheet-overlay" },
            onclick: move |_| on_toggle.call(false),
        }
        div {
            class: if is_open { "sheet open" } else { "sheet" },
            role: "dialog",
            aria_label: "Más opciones",
            div { class: "sheet-handle" }
            h3 { class: "sheet-title", "Más" }
            for (section_title, section_items) in sections {
                div { class: "sheet-section",
                    p { class: "sheet-section-label", "{section_title}" }
                    for item in section_items {
                        button {
                            class: "sheet-item",
                            onclick: {
                                let target = item.3;
                                move |_| {
                                    navigate.call(target);
                                    on_toggle.call(false);
                                }
                            },
                            Icon { name: item.1, class: "sheet-item-icon" }
                            div { class: "sheet-item-copy",
                                strong { "{item.0}" }
                                small { class: "muted", "{item.2}" }
                            }
                            span { class: "sheet-chevron" }
                        }
                    }
                }
            }
        }
    }
}
