use sim_snapshot::{sha256, Decoder, Encoder, Error, Kind};

#[test]
fn numbers_keep_their_exact_bit_patterns() {
    let patterns = [
        0,
        0x8000_0000_0000_0000,
        0x7ff0_0000_0000_0000,
        0xfff0_0000_0000_0000,
        0x7ff8_0000_0000_0001,
        0x7ff8_0000_0000_0002,
    ];
    let mut bytes = Vec::new();
    let mut output = Encoder::new(&mut bytes);
    for bits in patterns {
        output.f64(f64::from_bits(bits));
    }
    output.i32(-10);
    output.count(24).unwrap();

    let mut input = Decoder::new(&bytes);
    for bits in patterns {
        assert_eq!(input.f64().unwrap().to_bits(), bits);
    }
    assert_eq!(input.i32().unwrap(), -10);
    assert_eq!(input.count(24), Ok(24));
    assert_eq!(input.finish(), Ok(()));
}

#[test]
fn nested_records_have_stable_framing() {
    let mut bytes = Vec::new();
    let mut output = Encoder::new(&mut bytes);
    output
        .record()
        .field(1, Kind::Record, |child| {
            child.record().field(2, Kind::Bool, |value| {
                value.flag(true);
                Ok(())
            })
        })
        .unwrap();

    assert_eq!(bytes, [1, 0, 6, 8, 0, 0, 0, 2, 0, 1, 1, 0, 0, 0, 1]);
    let mut input = Decoder::new(&bytes);
    let mut record = input.record();
    let field = record.next_field().unwrap().unwrap();
    assert_eq!(field.id, 1);
    let value = field
        .decode(Kind::Record, |input| {
            let mut child = input.record();
            let field = child.next_field()?.expect("nested field");
            assert_eq!(field.id, 2);
            field.decode(Kind::Bool, |value| value.flag())
        })
        .unwrap();
    assert!(value);
    assert!(record.next_field().unwrap().is_none());
}

#[test]
fn failed_field_encoding_rolls_back() {
    let mut bytes = Vec::new();
    let mut output = Encoder::new(&mut bytes);
    let mut record = output.record();
    assert!(matches!(
        record.field(0, Kind::Bool, |_| Ok(())),
        Err(Error::NonCanonicalField {
            previous: 0,
            actual: 0
        })
    ));
    assert_eq!(
        record.field(1, Kind::Bool, |value| {
            value.flag(false);
            Err(Error::LengthOutOfRange)
        }),
        Err(Error::LengthOutOfRange)
    );
    record
        .field(1, Kind::Bool, |value| {
            value.flag(true);
            Ok(())
        })
        .unwrap();
    assert_eq!(
        record.field(2, Kind::Bytes, |value| {
            value.bytes(&[10, 20, 30]);
            Err(Error::LengthOutOfRange)
        }),
        Err(Error::LengthOutOfRange)
    );
    record.field(2, Kind::Bytes, |_| Ok(())).unwrap();
    assert_eq!(bytes, [1, 0, 1, 1, 0, 0, 0, 1, 2, 0, 5, 0, 0, 0, 0]);
}

#[test]
fn rejects_bad_lengths_tags_order_and_unconsumed_payload() {
    assert_eq!(Decoder::new(&[2]).flag(), Err(Error::InvalidBool(2)));
    assert_eq!(
        Decoder::new(&25u64.to_le_bytes()).count(24),
        Err(Error::LengthOutOfRange)
    );
    assert_eq!(
        Decoder::new(&[1, 0, 1, 255, 255, 255, 255])
            .record()
            .next_field()
            .err(),
        Some(Error::Truncated)
    );
    assert_eq!(
        Decoder::new(&[1, 0, 99, 0, 0, 0, 0])
            .record()
            .next_field()
            .err(),
        Some(Error::InvalidKind(99))
    );
    let mut repeated = Decoder::new(&[1, 0, 1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0]);
    let mut record = repeated.record();
    assert!(record.next_field().unwrap().is_some());
    assert_eq!(
        record.next_field().err(),
        Some(Error::NonCanonicalField {
            previous: 1,
            actual: 1
        })
    );
    let bytes = [1, 0, 1, 2, 0, 0, 0, 1, 1];
    let field = || Decoder::new(&bytes).record().next_field().unwrap().unwrap();
    assert_eq!(
        field().decode(Kind::Unsigned, |input| input.u8()),
        Err(Error::UnexpectedKind {
            expected: Kind::Unsigned,
            actual: Kind::Bool
        })
    );
    assert_eq!(
        field().decode(Kind::Bool, |input| input.flag()),
        Err(Error::TrailingBytes)
    );
}

#[test]
fn sha256_matches_reference_lengths_around_block_and_padding_boundaries() {
    for (length, expected) in [
        (
            55,
            "463eb28e72f82e0a96c0a4cc53690c571281131f672aa229e0d45ae59b598b59",
        ),
        (
            56,
            "da2ae4d6b36748f2a318f23e7ab1dfdf45acdc9d049bd80e59de82a60895f562",
        ),
        (
            64,
            "fdeab9acf3710362bd2658cdc9a29e8f9c757fcf9811603a8c447cd1d9151108",
        ),
        (
            65,
            "4bfd2c8b6f1eec7a2afeb48b934ee4b2694182027e6d0fc075074f2fabb31781",
        ),
    ] {
        let bytes: Vec<u8> = (0..length).collect();
        let digest: String = sha256(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(digest, expected);
    }
}
