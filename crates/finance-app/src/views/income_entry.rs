use chrono::{Local, NaiveDate};
use dioxus::prelude::*;
use finance_core::{CategoryId, format_cents_input, format_rate};

use crate::{
    components::{
        icon::{Icon, icon_for_category},
        method::{AccountPicker, MethodChips, MethodTarget},
    },
    state::{AppState, EntryCurrency, money_usd, money_ves},
};

#[derive(Props, Clone, PartialEq)]
pub struct IncomeEntryProps {
    pub state: Signal<AppState>,
}

#[derive(Props, Clone, PartialEq)]
struct IncomeChipProps {
    id: CategoryId,
    icon: &'static str,
    label: String,
    active: bool,
    state: Signal<AppState>,
}

#[component]
fn IncomeChip(props: IncomeChipProps) -> Element {
    let mut state = props.state;
    let id = props.id;
    let class = if props.active { "chip active" } else { "chip" };
    rsx! {
        button {
            class: class,
            onclick: move |_| { state.write().income_category_id = Some(id); },
            Icon { name: props.icon, class: "chip-icon" }
            span { "{props.label}" }
        }
    }
}

/// Datos precargados para una fila del historial de ingresos por día.
struct IncomeRow {
    category_name: String,
    category_icon: &'static str,
    amount_usd: String,
    converted: Option<String>,
    time: String,
}

/// Vista de Ingresos: botón Registrar que abre un modal con el formulario,
/// y debajo una tabla con los ingresos registrados por día (historial).
#[component]
pub fn IncomeEntry(props: IncomeEntryProps) -> Element {
    let mut state = props.state;
    let snapshot = state.read();
    let show_modal = snapshot.show_income_modal;

    // ── Historial por día: precalcular todo antes del RSX ──
    let incomes_by_day = snapshot.incomes_by_day();
    let income_days: Vec<(String, Vec<IncomeRow>, i64)> = incomes_by_day
        .into_iter()
        .map(|(day, incomes)| {
            let total: i64 = incomes.iter().map(|e| e.amount.cents()).sum();
            let rows: Vec<IncomeRow> = incomes
                .into_iter()
                .map(|income| {
                    let rate = snapshot.rate_value_for(income.local_date);
                    let converted = rate.map(|r| money_ves(income.amount.cents(), r));
                    let category_name = snapshot
                        .income_categories
                        .iter()
                        .find(|c| c.id == income.category_id)
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| income.category_id.get().to_string());
                    let category_icon = icon_for_category(&category_name, None);
                    IncomeRow {
                        category_name,
                        category_icon,
                        amount_usd: money_usd(income.amount.cents()),
                        converted: converted.flatten(),
                        time: income.received_at.format("%I:%M %p").to_string(),
                    }
                })
                .collect();
            (day, rows, total)
        })
        .collect();
    drop(snapshot);

    // ── Valores iniciales del modal (precalcular antes del RSX) ──
    let (
        entry_currency,
        amount_display,
        selected_category,
        income_date,
        rate_display,
        day_naive,
        history_rate,
        rate_input_empty,
        note,
        feedback,
    ) = {
        let s = state.read();
        (
            s.income_entry_currency,
            format_cents_input(&s.income_amount, s.income_entry_currency.code()),
            s.income_category_id,
            s.income_date.clone(),
            format_cents_input(&s.income_rate_input, "VES"),
            NaiveDate::parse_from_str(&s.income_date, "%Y-%m-%d")
                .unwrap_or_else(|_| Local::now().date_naive()),
            s.rate_value_for(
                NaiveDate::parse_from_str(&s.income_date, "%Y-%m-%d")
                    .unwrap_or_else(|_| Local::now().date_naive()),
            )
            .unwrap_or(0),
            s.income_rate_input.is_empty(),
            s.income_note.clone(),
            s.feedback.clone(),
        )
    };

    let income_uses_account = state.read().income_method.uses_account();

    let chips: Vec<IncomeChipProps> = {
        let s = state.read();
        s.income_categories
            .iter()
            .map(|category| IncomeChipProps {
                id: category.id,
                icon: icon_for_category(&category.name, category.icon.as_deref()),
                label: category.name.clone(),
                active: selected_category == Some(category.id),
                state,
            })
            .collect()
    };

    rsx! {
        div { class: "page",
            button {
                class: "primary wide",
                onclick: move |_| state.write().open_income_modal(),
                "Registrar ingreso"
            }

            if income_days.is_empty() {
                div { class: "card",
                    p { class: "muted", "Todavía no hay ingresos registrados." }
                }
            } else {
                for (day, rows, total_day_cents) in income_days {
                    div { class: "card",
                        h3 { "{day}" }
                        for row in rows {
                            div { class: "expense-row",
                                div { class: "expense-icon",
                                    Icon { name: row.category_icon, class: "row-icon" }
                                }
                                div { class: "expense-info",
                                    strong { "{row.category_name}" }
                                }
                                div { class: "expense-amounts",
                                    span { class: "expense-amount", "{row.amount_usd}" }
                                    if let Some(converted) = &row.converted {
                                        small { class: "muted", "({converted})" }
                                    }
                                }
                                small { class: "muted", "{row.time}" }
                            }
                        }
                        div { class: "muted", "Total del día: {money_usd(total_day_cents)}" }
                    }
                }
            }

            // ── Modal: formulario de ingreso ──
            if show_modal {
                div { class: "overlay", role: "dialog", aria_label: "Registrar ingreso",
                    div { class: "modal",
                        h3 { "Registrar ingreso" }

                        div { class: "modal-body",
                            // 1. Moneda
                            label { class: "field-label", "Moneda" }
                            div { class: "category-grid two",
                                button {
                                    class: if entry_currency == EntryCurrency::Usd { "chip active" } else { "chip" },
                                    onclick: move |_| state.write().income_entry_currency = EntryCurrency::Usd,
                                    "USD"
                                }
                                button {
                                    class: if entry_currency == EntryCurrency::Ves { "chip active" } else { "chip" },
                                    onclick: move |_| state.write().income_entry_currency = EntryCurrency::Ves,
                                    "Bs"
                                }
                            }

                            // 2. Importe
                            label { class: "field-label", "Importe ({entry_currency.label()})" }
                            input {
                                class: "amount-input",
                                value: amount_display,
                                inputmode: "numeric",
                                placeholder: "0.00",
                                oninput: move |event| {
                                    let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                    state.write().income_amount = digits;
                                },
                            }

                            // 3. Tipo de movimiento
                            MethodChips { state, target: MethodTarget::Income }
                            if income_uses_account {
                                AccountPicker { state, target: MethodTarget::Income }
                            }

                            // 4. Categoría
                            label { class: "field-label", "Categoría" }
                            div { class: "category-grid",
                                for chip in chips {
                                    IncomeChip { ..chip }
                                }
                            }

                            // 5. Fecha del ingreso
                            label { class: "field-label", "Fecha del ingreso" }
                            input {
                                class: "text-input",
                                r#type: "date",
                                value: income_date,
                                oninput: move |event| { state.write().income_date = event.value(); },
                            }

                            // 6. Tasa del dólar | botón actualizar
                            label { class: "field-label", "Tasa del dólar (Bs por USD)" }
                            div { class: "category-grid two",
                                input {
                                    class: "text-input",
                                    value: rate_display,
                                    inputmode: "numeric",
                                    placeholder: if history_rate > 0 {
                                        format!("Automática: {}", format_rate(history_rate))
                                    } else {
                                        "Ej. 857,89".to_owned()
                                    },
                                    oninput: move |event| {
                                        let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                                        state.write().income_rate_input = digits;
                                    },
                                }
                                button {
                                    class: "secondary",
                                    onclick: move |_| {
                                        let mut s = state.write();
                                        s.income_rate_input.clear();
                                        if let Some(rate) = s.rate_value_for(day_naive) {
                                            s.income_rate_input = rate.to_string();
                                        }
                                    },
                                    "Actualizar tasa"
                                }
                            }
                            if !rate_input_empty {
                                button { class: "link small-link", onclick: move |_| state.write().income_rate_input.clear(),
                                    "Usar tasa automática"
                                }
                            }

                            // 7. Nota
                            label { class: "field-label", "Nota (opcional)" }
                            input {
                                class: "text-input",
                                value: note,
                                placeholder: "Ej. sueldo",
                                maxlength: "200",
                                oninput: move |event| { state.write().income_note = event.value(); },
                            }

                            // 8. Evidencia
                            label { class: "field-label", "Evidencia (opcional)" }
                            label { class: "file-drop",
                                span { class: "file-drop-icon", Icon { name: "camera", class: "icon" } }
                                span { class: "file-drop-copy",
                                    strong { "Adjuntar imagen" }
                                    small { class: "muted", "Toca para elegir una foto" }
                                }
                                input {
                                    id: "evidence-file-income",
                                    class: "file-input-native",
                                    r#type: "file",
                                    accept: "image/*",
                                }
                            }

                            // 9. Botón guardar
                            if let Some(message) = &feedback {
                                p { class: "feedback", "{message}" }
                            }
                            button { class: "primary wide", onclick: move |_| state.write().add_income(),
                                "Guardar ingreso"
                            }
                            button { class: "secondary wide", onclick: move |_| state.write().close_income_modal(),
                                "Cancelar"
                            }
                        }
                    }
                }
            }
        }
    }
}
