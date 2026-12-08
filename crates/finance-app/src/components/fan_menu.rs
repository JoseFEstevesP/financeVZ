use crate::Icon;
use dioxus::prelude::*;

/// Un destino del menú abanico: etiqueta, icono y vista.
pub type FanItem = (&'static str, &'static str, crate::state::View);

/// Props del menú abanico radial.
#[derive(Props, Clone, PartialEq)]
pub struct FanMenuProps {
    pub is_open: bool,
    pub on_toggle: EventHandler<bool>,
    pub navigate: EventHandler<crate::state::View>,
    pub items: Vec<FanItem>,
}

/// Menú tipo abanico radial que se despliega desde una esquina inferior.
#[component]
pub fn FanMenu(props: FanMenuProps) -> Element {
    let FanMenuProps {
        is_open,
        on_toggle,
        navigate,
        items,
    } = props;
    let count = items.len() as f64;

    rsx! {
        // Fondo oscuro que cierra el menú al tocarlo
        div {
            class: if is_open { "fan-overlay open" } else { "fan-overlay" },
            onclick: move |_| on_toggle.call(false),
        }
        div {
            class: if is_open { "fan-container open" } else { "fan-container" },
            for (i, item) in items.iter().enumerate() {
                button {
                    class: "fan-item",
                    style: style_for(i, count, is_open),
                    onclick: {
                        let target = item.2;
                        move |_| {
                            navigate.call(target);
                            on_toggle.call(false);
                        }
                    },
                    Icon { name: item.1, class: "fan-item-icon" }
                    span { class: "fan-item-label", "{item.0}" }
                }
            }
        }
    }
}

fn style_for(i: usize, count: f64, is_open: bool) -> String {
    // Reparte los ítems en un semicírculo de 180° (de izquierda a derecha).
    let angle_deg = if count > 1.0 {
        180.0 - (i as f64) * (180.0 / (count - 1.0))
    } else {
        90.0
    };
    let rad = angle_deg.to_radians();
    let radius = 132.0;
    let x = rad.cos() * radius;
    let y = -(rad.sin() * radius);
    let delay = (i as f64) * 45.0;
    if is_open {
        format!(
            "transform: translate(calc(-50% + {x:.1}px), {y:.1}px) scale(1); opacity: 1; transition-delay: {delay:.0}ms;"
        )
    } else {
        "transform: translate(-50%, 0) scale(0.2); opacity: 0; transition-delay: 0ms;".to_string()
    }
}
