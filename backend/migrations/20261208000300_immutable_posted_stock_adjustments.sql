-- Posted stock adjustment documents can never be changed or deleted.
CREATE FUNCTION reject_posted_stock_adjustment_mutation()
RETURNS TRIGGER AS $$
BEGIN
    IF OLD.status = 'posted' THEN
        RAISE EXCEPTION 'Posted stock adjustments are immutable';
    END IF;
    IF TG_OP = 'DELETE' THEN
        RETURN OLD;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_posted_stock_adjustment_immutable
BEFORE UPDATE OR DELETE ON stock_adjustment
FOR EACH ROW EXECUTE FUNCTION reject_posted_stock_adjustment_mutation();
