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
pub struct AddProps {
    pub state: Signal<AppState>,
}

#[derive(Props, Clone, PartialEq)]
struct ChipProps {
    id: CategoryId,
    icon: &'static str,
    label: String,
    active: bool,
    state: Signal<AppState>,
}

#[component]
fn Chip(props: ChipProps) -> Element {
    let mut state = props.state;
    let id = props.id;
    let class = if props.active { "chip active" } else { "chip" };
    rsx! {
        button {
            class: class,
            onclick: move |_| { state.write().category_id = Some(id); },
            Icon { name: props.icon, class: "chip-icon" }
            span { "{props.label}" }
        }
    }
}

/// Datos precargados para una fila del historial de gastos por día.
struct ExpenseRow {
    category_name: String,
    category_icon: &'static str,
    amount_usd: String,
    converted: Option<String>,
    time: String,
}

/// Vista de Gastos: botón Registrar que abre un modal con el formulario,
/// y debajo una tabla con los gastos registrados por día (historial).
#[component]
pub fn Add(props: AddProps) -> Element {
    let mut state = props.state;
    let snapshot = state.read();
    let show_modal = snapshot.show_expense_modal;

    // ── Historial por día: precalcular todo antes del RSX ──
    let expenses_by_day = snapshot.expenses_by_day();
    let expense_days: Vec<(String, Vec<ExpenseRow>, i64)> = expenses_by_day
        .into_iter()
        .map(|(day, expenses)| {
            let total: i64 = expenses.iter().map(|e| e.amount.cents()).sum();
            let rows: Vec<ExpenseRow> = expenses
                .into_iter()
                .map(|expense| {
                    let rate = snapshot.rate_value_for(expense.local_date);
                    let converted = rate.map(|r| money_ves(expense.amount.cents(), r));
                    let category_name = snapshot
                        .categories
                        .iter()
                        .find(|c| c.id == expense.category_id)
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| expense.category_id.get().to_string());
                    let category_icon = icon_for_category(&category_name, None);
                    ExpenseRow {
                        category_name,
                        category_icon,
                        amount_usd: money_usd(expense.amount.cents()),
                        converted: converted.flatten(),
                        time: expense.spent_at.format("%I:%M %p").to_string(),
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
        expense_date,
        rate_display,
        day_naive,
        history_rate,
        rate_input_empty,
        note,
        evidence_name,
        feedback,
    ) = {
        let s = state.read();
        (
            s.entry_currency,
            format_cents_input(&s.amount, s.entry_currency.code()),
            s.category_id,
            s.expense_date.clone(),
            format_cents_input(&s.expense_rate_input, "VES"),
            NaiveDate::parse_from_str(&s.expense_date, "%Y-%m-%d")
                .unwrap_or_else(|_| Local::now().date_naive()),
            s.rate_value_for(
                NaiveDate::parse_from_str(&s.expense_date, "%Y-%m-%d")
                    .unwrap_or_else(|_| Local::now().date_naive()),
            )
            .unwrap_or(0),
            s.expense_rate_input.is_empty(),
            s.note.clone(),
            s.evidence_name.clone(),
            s.feedback.clone(),
        )
    };

    let chips: Vec<ChipProps> = {
        let s = state.read();
        s.categories
            .iter()
            .map(|category| ChipProps {
                id: category.id,
                icon: icon_for_category(&category.name, category.icon.as_deref()),
                label: category.name.clone(),
                active: selected_category == Some(category.id),
                state,
            })
            .collect()
    };

    let expense_uses_account = state.read().expense_method.uses_account();

    rsx! {
        div { class: "page",
            button {
                class: "primary wide",
                onclick: move |_| state.write().open_expense_modal(),
                "Registrar gasto"
            }

            if expense_days.is_empty() {
                div { class: "card",
                    p { class: "muted", "Todavía no hay gastos registrados." }
                }
            } else {
                for (day, rows, total_day_cents) in expense_days {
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

            // ── Modal: formulario de gasto ──
            if show_modal {
                div { class: "overlay", role: "dialog", aria_label: "Registrar gasto",
                    div { class: "modal",
                        h3 { "Registrar gasto" }

                        div { class: "modal-body",
                            // 1. Moneda
                        label { class: "field-label", "Moneda" }
                        div { class: "category-grid two",
                            button {
                                class: if entry_currency == EntryCurrency::Usd { "chip active" } else { "chip" },
                                onclick: move |_| state.write().set_entry_currency(EntryCurrency::Usd),
                                "USD"
                            }
                            button {
                                class: if entry_currency == EntryCurrency::Ves { "chip active" } else { "chip" },
                                onclick: move |_| state.write().set_entry_currency(EntryCurrency::Ves),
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
                                state.write().amount = digits;
                            },
                        }

                        // 3. Tipo de movimiento
                        MethodChips { state, target: MethodTarget::Expense }
                        if expense_uses_account {
                            AccountPicker { state, target: MethodTarget::Expense }
                        }

                        // 4. Categoría
                        label { class: "field-label", "Categoría" }
                        div { class: "category-grid",
                            for chip in chips {
                                Chip { ..chip }
                            }
                        }

                        // 5. Fecha del gasto
                        label { class: "field-label", "Fecha del gasto" }
                        input {
                            class: "text-input",
                            r#type: "date",
                            value: expense_date,
                            oninput: move |event| { state.write().expense_date = event.value(); },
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
                                    state.write().expense_rate_input = digits;
                                },
                            }
                            button {
                                class: "secondary",
                                onclick: move |_| {
                                    let mut s = state.write();
                                    s.expense_rate_input.clear();
                                    if let Some(rate) = s.rate_value_for(day_naive) {
                                        s.expense_rate_input = rate.to_string();
                                    }
                                },
                                "Actualizar tasa"
                            }
                        }
                        if !rate_input_empty {
                            button { class: "link small-link", onclick: move |_| state.write().expense_rate_input.clear(),
                                "Usar tasa automática"
                            }
                        }

                        // 7. Nota
                        label { class: "field-label", "Nota (opcional)" }
                        input {
                            class: "text-input",
                            value: note,
                            placeholder: "Ej. almuerzo",
                            maxlength: "200",
                            oninput: move |event| { state.write().note = event.value(); },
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
                                id: "evidence-file",
                                class: "file-input-native",
                                r#type: "file",
                                accept: "image/*",
                            }
                        }
                        if let Some(name) = &evidence_name {
                            div { class: "evidence-row",
                                span { class: "grow muted",
                                    Icon { name: "paperclip", class: "inline-icon" }
                                    "{name}"
                                }
                                button { class: "link small-link", onclick: move |_| state.write().clear_evidence(),
                                    "Quitar"
                                }
                            }
                        }

                        // 9. Botón guardar
                        if let Some(message) = &feedback {
                            p { class: "feedback", "{message}" }
                        }
                        button { class: "primary wide", onclick: move |_| state.write().add_expense(),
                            "Guardar gasto"
                        }
                        button { class: "secondary wide", onclick: move |_| state.write().close_expense_modal(),
                            "Cancelar"
                        }
                        }
                    }
                }
            }
        }
    }
}
