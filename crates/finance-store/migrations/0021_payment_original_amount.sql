ALTER TABLE recurring_payments ADD COLUMN original_amount_cents INTEGER;
ALTER TABLE recurring_payments ADD COLUMN original_currency TEXT;
