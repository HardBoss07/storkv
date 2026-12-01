//! RESP2/RESP3 value model shared by the decoder and encoder.
//!
//! Parsing lives in [`super::codec_decode`] and rendering in [`super::codec_encode`].

use bytes::Bytes;

/// RESP2 protocol version.
pub(crate) const RESP2_VERSION: u8 = 2;
/// RESP3 protocol version.
pub(crate) const RESP3_VERSION: u8 = 3;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Resp {
    Simple(Bytes),
    Error(Bytes),
    Integer(i64),
    Bulk(Option<Bytes>),
    Array(Option<Vec<Self>>),
    Boolean(bool),
    Double(f64),
    Null,
    Map(Vec<(Self, Self)>),
    Set(Vec<Self>),
    Push(Vec<Self>),
    Verbatim(Bytes),
    BigNumber(Bytes),
}

impl Resp {
    pub(crate) fn simple(text: impl Into<Bytes>) -> Self {
        Self::Simple(text.into())
    }

    pub(crate) fn error(text: impl Into<Bytes>) -> Self {
        Self::Error(text.into())
    }

    pub(crate) fn bulk(value: impl Into<Bytes>) -> Self {
        Self::Bulk(Some(value.into()))
    }

    pub(crate) const fn null() -> Self {
        Self::Bulk(None)
    }

    pub(crate) const fn array(values: Vec<Self>) -> Self {
        Self::Array(Some(values))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ParseError {
    Protocol(String),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Protocol(message) => formatter.write_str(message),
        }
    }
}
