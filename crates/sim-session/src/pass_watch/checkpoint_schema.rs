use super::*;

sim_snapshot::state_record!(PassWatch { 1 => pairs, 2 => last });

sim_snapshot::state_record!(Pair { 1 => settled, 2 => ahead });

impl PassWatch {
    pub(crate) fn snapshot_validate_structure(&self, n: usize) -> Result<(), &'static str> {
        if (self.pairs.is_empty() && self.last.is_empty())
            || (self.pairs.len() == n * n && self.last.len() == n)
        {
            Ok(())
        } else {
            Err("PassWatch indexed arrays")
        }
    }
}
