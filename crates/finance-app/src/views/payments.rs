use chrono::Datelike;
use dioxus::prelude::*;
use finance_core::{
    CategoryId, MovementMethod, PaymentMethod, PaymentStatus, RecurringKind, RecurringPayment,
    RecurringPaymentId, format_cents_input,
};

use crate::{
    components::icon::{Icon, icon_for_category},
    state::{
        AppState, EntryCurrency, PaymentKind, display_ves, format_date, money_usd, money_ves,
        payment_status_text,
    },
    views::payment_entry::PaymentEntry,
};

#[derive(Props, Clone, PartialEq)]
pub struct PaymentsProps {
    pub state: Signal<AppState>,
}

#[derive(Props, Clone, PartialEq)]
struct CategoryChipProps {
    id: CategoryId,
    icon: &'static str,
    label: String,
    active: bool,
    state: Signal<AppState>,
}

#[component]
fn CategoryChip(props: CategoryChipProps) -> Element {
    let mut state = props.state;
    let id = props.id;
    let class = if props.active { "chip active" } else { "chip" };
    rsx! {
        button {
            class: class,
            onclick: move |_| { state.write().payment_category_id = Some(id); },
            Icon { name: props.icon, class: "chip-icon" }
            span { "{props.label}" }
        }
    }
}

#[derive(Props, Clone, PartialEq)]
struct MethodChipProps {
    method: PaymentMethod,
    icon: &'static str,
    active: bool,
    state: Signal<AppState>,
}

#[component]
fn MethodChip(props: MethodChipProps) -> Element {
    let mut state = props.state;
    let method = props.method;
    let class = if props.active { "chip active" } else { "chip" };
    rsx! {
        button {
            class: class,
            onclick: move |_| { state.write().payment_method = method; },
            Icon { name: props.icon, class: "chip-icon" }
            span { "{method.label()}" }
        }
    }
}

struct PaymentRow {
    id: RecurringPaymentId,
    name: String,
    amount: String,
    secondary: Option<String>,
    status: String,
    kind: RecurringKind,
    detail: String,
    recommendation: Option<String>,
    done: bool,
    urgent: bool,
    partial: bool,
    can_abonar: bool,
}

fn next_monthly_day(today: chrono::NaiveDate, day: u8) -> chrono::NaiveDate {
    use chrono::Datelike;
    let clamp = |y: i32, m: u32, d: u8| {
        (1..=d)
            .rev()
            .find_map(|d| chrono::NaiveDate::from_ymd_opt(y, m, d.into()))
            .unwrap_or(today)
    };
    let this = clamp(today.year(), today.month(), day);
    if this >= today {
        return this;
    }
    let (y, m) = if today.month() == 12 {
        (today.year() + 1, 1)
    } else {
        (today.year(), today.month() + 1)
    };
    clamp(y, m, day)
}

fn credit_recommendation(payment: &RecurringPayment, today: chrono::NaiveDate) -> Option<String> {
    if payment.method != PaymentMethod::CreditCard {
        return None;
    }
    let closing = payment.statement_closing_day?;
    let due = payment.payment_due_day?;
    let next_closing = next_monthly_day(today, closing);
    let before_closing = next_closing.pred_opt()?;
    let next_due = next_monthly_day(today, due);
    let amount = crate::state::money_usd(payment.amount.cents());
    let amount_note = if payment.amount.cents() > 0 {
        format!("Paga {amount} ")
    } else {
        "Paga el saldo ".to_owned()
    };
    Some(format!(
        "{amount_note}antes del {} (1 día antes del corte) para reportar menor saldo; paga antes del {} para evitar mora/intereses. Orientación general, confirma con tu emisor.",
        crate::state::format_date(before_closing),
        crate::state::format_date(next_due)
    ))
}

#[component]
pub fn Payments(props: PaymentsProps) -> Element {
    let mut state = props.state;
    let snapshot = state.read();
    let rate = snapshot.exchange_rate_cents;
    let today = chrono::Local::now().date_naive();
    let rows: Vec<PaymentRow> = snapshot
        .payments
        .iter()
        .filter(|payment| {
            let status = payment.status(today);
            let is_done = status == PaymentStatus::Paid
                || (!payment.is_one_time()
                    && !payment.no_due_date
                    && payment.last_paid_period == Some((today.year(), today.month())));
            // Los pagos de fecha única o sin fecha desaparecen al pagarse;
            // los mensuales pagados este mes siguen visibles como "Pagado este mes".
            !(is_done && (payment.is_one_time() || payment.no_due_date))
        })
        .map(|payment| {
            let status = payment.status(today);
            let schedule = if payment.no_due_date {
                "sin fecha de vencimiento".to_owned()
            } else {
                match payment.due_date {
                    Some(date) => format!("fecha {}", format_date(date)),
                    None if payment.due_day_last => "último día del mes".to_owned(),
                    None => format!("día {}", payment.due_day),
                }
            };
            let mut detail = vec![payment.method.label().to_owned(), schedule];
            if payment.method == PaymentMethod::CreditCard
                && let (Some(close), Some(due)) =
                    (payment.statement_closing_day, payment.payment_due_day)
            {
                detail.push(format!("corte día {close}"));
                detail.push(format!("límite día {due}"));
            }
            if let Some(note) = payment.note.as_deref()
                && !note.trim().is_empty()
            {
                detail.push(note.trim().to_owned());
            }
            let recommendation = credit_recommendation(payment, today);
            let paid_this_period = !payment.is_one_time()
                && !payment.no_due_date
                && payment.last_paid_period == Some((today.year(), today.month()));
            let done = status == PaymentStatus::Paid || paid_this_period;
            if (payment.is_one_time() || payment.no_due_date)
                && payment.paid_cents > 0
                && payment.paid_cents < payment.amount.cents()
            {
                detail.push(format!(
                    "Abonado {} de {}",
                    money_usd(payment.paid_cents),
                    money_usd(payment.amount.cents())
                ));
            }
            let remaining = payment.remaining_cents();
            let display_cents = if done {
                payment.amount.cents()
            } else {
                remaining
            };
            let show_original = display_cents == payment.amount.cents();
            let secondary = display_ves(
                display_cents,
                rate,
                if show_original {
                    payment.original_amount_cents
                } else {
                    None
                },
                if show_original {
                    payment.original_currency.as_deref()
                } else {
                    None
                },
            )
            .or_else(|| money_ves(display_cents, rate));
            PaymentRow {
                id: payment.id,
                name: payment.name.clone(),
                amount: money_usd(display_cents),
                secondary,
                status: if paid_this_period {
                    format!("Pagado este mes · {}", payment_status_text(status))
                } else {
                    payment_status_text(status)
                },
                kind: payment.kind,
                detail: detail.join(" · "),
                recommendation,
                done,
                urgent: !paid_this_period
                    && matches!(
                        status,
                        PaymentStatus::Overdue(_) | PaymentStatus::DueSoon(_)
                    ),
                partial: (payment.is_one_time() || payment.no_due_date)
                    && payment.paid_cents > 0
                    && !done,
                can_abonar: (payment.is_one_time() || payment.no_due_date)
                    && !done
                    && remaining > 0,
            }
        })
        .collect();
    let name = snapshot.payment_name.clone();
    let amount_display =
        format_cents_input(&snapshot.payment_amount, snapshot.entry_currency.code());
    let day = snapshot.payment_day.clone();
    let payment_date = snapshot.payment_date.clone();
    let note = snapshot.payment_note.clone();
    let cashea_initial = snapshot.cashea_initial.clone();
    let cashea_installments = snapshot.cashea_installments.clone();
    let cashea_installment = snapshot.cashea_installment.clone();
    let cashea_purchase_date = snapshot.cashea_purchase_date.clone();
    let credit_closing_day = snapshot.credit_closing_day.clone();
    let credit_due_day = snapshot.credit_due_day.clone();
    let entry_currency = snapshot.entry_currency;
    let pending_income_name = snapshot.pending_income_name.clone();
    let pending_income_amount = snapshot.pending_income_amount.clone();
    let pending_income_currency = snapshot.pending_income_currency;
    let pending_income_method = snapshot.pending_income_method;
    let pending_income_note = snapshot.pending_income_note.clone();
    let cashea_total = crate::state::parse_cents(&snapshot.payment_amount)
        .map(|cents| format_cents_input(&cents.to_string(), entry_currency.code()))
        .unwrap_or_else(|| "—".into());
    let payment_kind = snapshot.payment_kind;
    let payment_no_due = snapshot.payment_no_due;
    let payment_method = snapshot.payment_method;
    let payment_due_day_last = snapshot.payment_due_day_last;
    let payment_start_next_month = snapshot.payment_start_next_month;
    let show_payment_options = snapshot.show_payment_options;
    let selected = snapshot.payment_category_id;
    let chips: Vec<CategoryChipProps> = snapshot
        .categories
        .iter()
        .map(|category| CategoryChipProps {
            id: category.id,
            icon: icon_for_category(&category.name, category.icon.as_deref()),
            label: category.name.clone(),
            active: selected == Some(category.id),
            state,
        })
        .collect();
    let feedback = snapshot.feedback.clone();
    let pending_income_feedback = snapshot.feedback.clone();
    let recurring_kind = snapshot.recurring_kind;
    let snapshot_pending_incomes = snapshot.pending_incomes.clone();
    drop(snapshot);
    let methods = [
        PaymentMethod::Cashea,
        PaymentMethod::Transfer,
        PaymentMethod::Cash,
        PaymentMethod::CreditCard,
        PaymentMethod::Other,
    ];

    rsx! {
        div { class: "page",
            PaymentEntry { state }
            div { class: "card",
                h3 { "Pagos por hacer" }
                p { class: "muted",
                    "Los mensuales se programan de nuevo al pagarlos; los de fecha única quedan marcados como pagados."
                }
                if rows.is_empty() {
                    p { class: "muted", "Aún no tienes pagos registrados." }
                } else {
                    for row in rows {
                        div { class: "payment-row",
                            div { class: "grow",
                                strong { "{row.name}" }
                                small { class: "muted", "{row.kind.label()}" }
                                small { class: if row.urgent { "muted urgent" } else { "muted" }, "{row.status}" }
                                small { class: "muted", "{row.detail}" }
                                if let Some(recommendation) = row.recommendation {
                                    small { class: "muted", "{recommendation}" }
                                }
                                if let Some(secondary) = row.secondary {
                                    small { class: "muted", "{secondary}" }
                                }
                            }
                            span { class: "expense-amount", "{row.amount}" }
                            if row.can_abonar {
                                button {
                                    class: "chip small",
                                    onclick: move |_| state.write().request_abono(row.id),
                                    "Abonar"
                                }
                            }
                            if !row.done {
                                button {
                                    class: "primary small",
                                    onclick: move |_| state.write().request_payment(row.id),
                                    if row.partial { "Pagar resto" } else { "Pagar" }
                                }
                            }
                            button {
                                class: "icon-button",
                                aria_label: "Eliminar pago",
                                onclick: move |_| state.write().request_remove_payment(row.id),
                                Icon { name: "close", class: "icon" }
                            }
                        }
                    }
                }
            }

            div { class: "card",
                h3 { "Nuevo pago" }
                p { class: "muted", "Registra una deuda o pago. Solo completa lo necesario." }

                label { class: "field-label", "Nombre" }
                input {
                    class: "text-input",
                    value: name,
                    placeholder: "Ej. Luz / Fiado tienda",
                    maxlength: "40",
                    oninput: move |event| { state.write().payment_name = event.value(); },
                }

                if payment_method != PaymentMethod::Cashea {
                    label { class: "field-label", if payment_method == PaymentMethod::CreditCard { "Monto a pagar (opcional)" } else { "Importe" } }
                    input {
                        class: "amount-input",
                        value: amount_display,
                        inputmode: "numeric",
                        placeholder: "0.00",
                        oninput: move |event| {
                            let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                            state.write().payment_amount = digits;
                        },
                    }
                }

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

                label { class: "field-label", "Método" }
                div { class: "category-grid two",
                    for method in methods {
                        MethodChip {
                            method,
                            icon: match method {
                                PaymentMethod::Cashea => "cashea",
                                PaymentMethod::Transfer => "transfer",
                                PaymentMethod::Cash => "cash",
                                PaymentMethod::CreditCard => "card",
                                PaymentMethod::Other => "other",
                            },
                            active: payment_method == method,
                            state,
                        }
                    }
                }

                if payment_method == PaymentMethod::Cashea {
                    p { class: "muted", "Cashea: inicial + cuotas cada 14 días (sin interés)." }
                    label { class: "field-label", "Fecha de compra" }
                    input {
                        class: "text-input",
                        r#type: "date",
                        value: cashea_purchase_date,
                        oninput: move |event| { state.write().cashea_purchase_date = event.value(); },
                    }
                    label { class: "field-label", "Pago inicial" }
                    input {
                        class: "amount-input",
                        value: format_cents_input(&cashea_initial, entry_currency.code()),
                        inputmode: "numeric",
                        placeholder: "0.00 (puede ser 0)",
                        oninput: move |event| {
                            let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                            let mut s = state.write();
                            s.cashea_initial = digits;
                            s.sync_cashea_total();
                        },
                    }
                    label { class: "field-label", "Cantidad de cuotas" }
                    input {
                        class: "text-input",
                        value: cashea_installments,
                        inputmode: "numeric",
                        placeholder: "3",
                        maxlength: "2",
                        oninput: move |event| {
                            let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                            let mut s = state.write();
                            s.cashea_installments = digits;
                            s.sync_cashea_total();
                        },
                    }
                    label { class: "field-label", "Monto de cada cuota" }
                    input {
                        class: "amount-input",
                        value: format_cents_input(&cashea_installment, entry_currency.code()),
                        inputmode: "numeric",
                        placeholder: "0.00",
                        oninput: move |event| {
                            let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                            let mut s = state.write();
                            s.cashea_installment = digits;
                            s.sync_cashea_total();
                        },
                    }
                    p { class: "muted", "Total: {cashea_total}" }
                } else if payment_method == PaymentMethod::CreditCard {
                    p { class: "muted", "Tarjeta de crédito: registra corte y día límite. El monto puede quedar en 0 y actualizarse después." }
                    label { class: "field-label", "Día de corte" }
                    input {
                        class: "text-input",
                        value: credit_closing_day,
                        inputmode: "numeric",
                        placeholder: "20",
                        maxlength: "2",
                        oninput: move |event| {
                            let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                            state.write().credit_closing_day = digits;
                        },
                    }
                    label { class: "field-label", "Día límite de pago" }
                    input {
                        class: "text-input",
                        value: credit_due_day,
                        inputmode: "numeric",
                        placeholder: "15",
                        maxlength: "2",
                        oninput: move |event| {
                            let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                            state.write().credit_due_day = digits;
                        },
                    }
                } else {
                    label { class: "field-label", "Vencimiento" }
                    div { class: "category-grid three",
                        button {
                            class: if !payment_no_due && payment_kind == PaymentKind::Monthly { "chip active" } else { "chip" },
                            onclick: move |_| {
                                let mut s = state.write();
                                s.payment_no_due = false;
                                s.payment_kind = PaymentKind::Monthly;
                            },
                            "Mensual"
                        }
                        button {
                            class: if !payment_no_due && payment_kind == PaymentKind::OneTime { "chip active" } else { "chip" },
                            onclick: move |_| {
                                let mut s = state.write();
                                s.payment_no_due = false;
                                s.payment_kind = PaymentKind::OneTime;
                            },
                            "Fecha única"
                        }
                        button {
                            class: if payment_no_due { "chip active" } else { "chip" },
                            onclick: move |_| {
                                let mut s = state.write();
                                s.payment_no_due = true;
                            },
                            "Sin fecha"
                        }
                    }

                    if payment_no_due {
                        p { class: "muted", "Sin fecha de vencimiento. Queda pendiente hasta que la marques como pagada (ej. fiado/deuda)." }
                    } else if payment_kind == PaymentKind::Monthly {
                        if !payment_due_day_last {
                            label { class: "field-label", "Día del mes" }
                            input {
                                class: "text-input",
                                value: day,
                                inputmode: "numeric",
                                placeholder: "25",
                                maxlength: "2",
                                oninput: move |event| { state.write().payment_day = event.value(); },
                            }
                        }
                        div { class: "row-buttons",
                            button {
                                class: if payment_due_day_last { "chip active" } else { "chip" },
                                onclick: move |_| {
                                    let mut s = state.write();
                                    s.payment_due_day_last = !s.payment_due_day_last;
                                },
                                "Último día del mes"
                            }
                            button {
                                class: if payment_start_next_month { "chip active" } else { "chip" },
                                onclick: move |_| {
                                    let mut s = state.write();
                                    s.payment_start_next_month = !s.payment_start_next_month;
                                },
                                "Empieza el mes que viene"
                            }
                        }
                    } else {
                        label { class: "field-label", "Fecha" }
                        input {
                            class: "text-input",
                            r#type: "date",
                            value: payment_date,
                            oninput: move |event| { state.write().payment_date = event.value(); },
                        }
                        p { class: "date-hint", "Formato: dd/mm/aaaa." }
                    }
                }

                button {
                    class: "secondary wide spaced",
                    onclick: move |_| {
                        let mut s = state.write();
                        s.show_payment_options = !s.show_payment_options;
                    },
                    if show_payment_options { "Ocultar opciones" } else { "Más opciones (categoría, nota, tipo)" }
                }

                if show_payment_options {
                    label { class: "field-label", "Tipo de registro" }
                    div { class: "category-grid two",
                        button {
                            class: if recurring_kind == RecurringKind::Payment { "chip active" } else { "chip" },
                            onclick: move |_| state.write().recurring_kind = RecurringKind::Payment,
                            "Pago"
                        }
                        button {
                            class: if recurring_kind == RecurringKind::Expense { "chip active" } else { "chip" },
                            onclick: move |_| state.write().recurring_kind = RecurringKind::Expense,
                            "Gasto recurrente"
                        }
                    }

                    label { class: "field-label", "Categoría" }
                    div { class: "category-grid",
                        for chip in chips {
                            CategoryChip { ..chip }
                        }
                    }

                    label { class: "field-label", "Nota (opcional)" }
                    input {
                        class: "text-input",
                        value: note,
                        placeholder: "Ej. fiado tienda / cuota 3/6",
                        maxlength: "200",
                        oninput: move |event| { state.write().payment_note = event.value(); },
                    }
                }

                if let Some(message) = feedback.as_deref() {
                    p { class: "feedback", "{message}" }
                }
                button { class: "primary wide", onclick: move |_| state.write().add_payment(),
                    "Crear pago"
                }
            }

            div { class: "card",
                h3 { "Por recibir" }
                p { class: "muted", "Cuando alguien te debe plata, anótalo aquí y marca como recibido al cobrarlo." }

                label { class: "field-label", "Nombre del cobro" }
                input {
                    class: "text-input",
                    value: pending_income_name,
                    placeholder: "Ej. Juan · fiado",
                    maxlength: "60",
                    oninput: move |event| { state.write().pending_income_name = event.value(); },
                }

                label { class: "field-label", "Monto" }
                input {
                    class: "amount-input",
                    value: format_cents_input(&pending_income_amount, pending_income_currency.code()),
                    inputmode: "numeric",
                    placeholder: "0.00",
                    oninput: move |event| {
                        let digits: String = event.value().chars().filter(|c| c.is_ascii_digit()).collect();
                        state.write().pending_income_amount = digits;
                    },
                }

                label { class: "field-label", "Moneda" }
                div { class: "category-grid two",
                    button {
                        class: if pending_income_currency == EntryCurrency::Usd { "chip active" } else { "chip" },
                        onclick: move |_| state.write().pending_income_currency = EntryCurrency::Usd,
                        "USD"
                    }
                    button {
                        class: if pending_income_currency == EntryCurrency::Ves { "chip active" } else { "chip" },
                        onclick: move |_| state.write().pending_income_currency = EntryCurrency::Ves,
                        "Bs"
                    }
                }

                label { class: "field-label", "Cómo te van a pagar" }
                div { class: "category-grid two",
                    button {
                        class: if pending_income_method == MovementMethod::Cash { "chip active" } else { "chip" },
                        onclick: move |_| state.write().pending_income_method = MovementMethod::Cash,
                        Icon { name: "cash", class: "chip-icon" }
                        span { "Efectivo" }
                    }
                    button {
                        class: if pending_income_method == MovementMethod::BankTransfer { "chip active" } else { "chip" },
                        onclick: move |_| state.write().pending_income_method = MovementMethod::BankTransfer,
                        Icon { name: "transfer", class: "chip-icon" }
                        span { "Transferencia" }
                    }
                    button {
                        class: if pending_income_method == MovementMethod::Other { "chip active" } else { "chip" },
                        onclick: move |_| state.write().pending_income_method = MovementMethod::Other,
                        Icon { name: "other", class: "chip-icon" }
                        span { "Otro" }
                    }
                }

                label { class: "field-label", "Nota (opcional)" }
                input {
                    class: "text-input",
                    value: pending_income_note,
                    placeholder: "Ej. pago semanal",
                    maxlength: "200",
                    oninput: move |event| { state.write().pending_income_note = event.value(); },
                }

                button {
                    class: "primary wide",
                    onclick: move |_| state.write().add_pending_income(),
                    "+ Agregar cobro pendiente"
                }

                if snapshot_pending_incomes.is_empty() {
                    p { class: "muted", "No tienes cobros pendientes." }
                } else {
                    for item in snapshot_pending_incomes {
                        div { class: "expense-row",
                            div { class: "expense-icon",
                                Icon { name: "income", class: "row-icon" }
                            }
                            div { class: "expense-info",
                                strong { "{item.name}" }
                                small { class: "muted", "{item.currency.code()} · {item.method.label()}" }
                                if !item.note.is_empty() {
                                    small { class: "muted", "{item.note}" }
                                }
                            }
                            div { class: "expense-amounts",
                                span { class: "expense-amount", "{crate::state::money_in(item.amount_cents, item.currency.code())}" }
                            }
                            div { class: "expense-actions",
                                button {
                                    class: "chip small",
                                    onclick: move |_| state.write().request_receive_income(item.id),
                                    "Recibir"
                                }
                                button {
                                    class: "icon-button",
                                    aria_label: "Eliminar cobro pendiente",
                                    onclick: move |_| state.write().remove_pending_income(item.id),
                                    Icon { name: "close", class: "icon" }
                                }
                            }
                        }
                    }
                }

                if let Some(message) = pending_income_feedback {
                    p { class: "feedback", "{message}" }
                }
            }
        }
    }
}
