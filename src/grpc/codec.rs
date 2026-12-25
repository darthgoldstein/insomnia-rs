//! Raw-bytes tonic codec: passes gRPC frames through untouched so `prost-reflect` does the (de)serialising.

use super::*;

/// Passes gRPC message bytes through untouched; public so the benchmark server can use it.
#[derive(Debug, Clone, Copy, Default)]
pub struct RawCodec;
/// The encoder half of [`RawCodec`].
#[derive(Debug)]
pub struct RawEnc;
/// The decoder half of [`RawCodec`].
#[derive(Debug)]
pub struct RawDec;

impl Encoder for RawEnc {
    type Item = Vec<u8>;
    type Error = Status;
    fn encode(&mut self, item: Vec<u8>, dst: &mut EncodeBuf<'_>) -> Result<(), Status> {
        dst.put_slice(&item);
        Ok(())
    }
}
impl Decoder for RawDec {
    type Item = Vec<u8>;
    type Error = Status;
    fn decode(&mut self, src: &mut DecodeBuf<'_>) -> Result<Option<Vec<u8>>, Status> {
        let mut v = vec![0u8; src.remaining()];
        src.copy_to_slice(&mut v);
        Ok(Some(v))
    }
}
impl Codec for RawCodec {
    type Encode = Vec<u8>;
    type Decode = Vec<u8>;
    type Encoder = RawEnc;
    type Decoder = RawDec;
    fn encoder(&mut self) -> RawEnc {
        RawEnc
    }
    fn decoder(&mut self) -> RawDec {
        RawDec
    }
}
