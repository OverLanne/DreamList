use serde::{Deserialize, Deserializer, Serialize};
use std::{fmt, num::NonZeroU64, str::FromStr};
use uuid::Uuid;
macro_rules! identifier {
    ($($name:ident),+)=>{$(
        #[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord,Hash,Serialize)]
        #[serde(transparent)]pub struct $name(Uuid);
        impl $name {pub fn new()->Self{Self(Uuid::new_v4())}}
        impl Default for $name{fn default()->Self{Self::new()}}
        impl fmt::Display for $name{fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{self.0.fmt(f)}}
        impl FromStr for $name{type Err=String;fn from_str(value:&str)->Result<Self,String>{let id=Uuid::parse_str(value).map_err(|e|e.to_string())?;if id.is_nil(){Err("Нулевой UUID недопустим".into())}else{Ok(Self(id))}}}
        impl<'de> Deserialize<'de> for $name{fn deserialize<D:Deserializer<'de>>(d:D)->Result<Self,D::Error>{let value=String::deserialize(d)?;value.parse().map_err(serde::de::Error::custom)}}
    )+};
}
identifier!(LibraryId, CardId, MediaId, TagId, TabId);
impl TagId {
    pub(crate) fn color_seed(self) -> u8 {
        self.0.as_bytes().iter().copied().fold(0, u8::wrapping_add)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CardNumber(NonZeroU64);
impl CardNumber {
    pub fn new(value: u64) -> Option<Self> {
        NonZeroU64::new(value).map(Self)
    }
    pub fn get(self) -> u64 {
        self.0.get()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Revision(NonZeroU64);
impl Revision {
    pub fn first() -> Self {
        Self(NonZeroU64::MIN)
    }
    pub fn get(self) -> u64 {
        self.0.get()
    }
    pub fn next(self) -> Option<Self> {
        self.get()
            .checked_add(1)
            .and_then(NonZeroU64::new)
            .map(Self)
    }
}
