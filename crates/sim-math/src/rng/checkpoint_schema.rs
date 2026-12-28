use super::Rng;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

impl State for Rng {
    const KIND: Kind = Kind::Sequence;

    fn write(&self, output: &mut Encoder<'_>) -> Result<(), Error> {
        self.snapshot_words().write(output)
    }

    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        Self::from_snapshot_words(State::read(input)?).ok_or(Error::InvalidVariant(0))
    }
}
