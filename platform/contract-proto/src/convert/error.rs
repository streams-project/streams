//! `contract.v1.ErrorBody` conversions.

use contract::error::{ErrorBody, Notice};

use crate::contract as p;
use crate::convert::common::{error_code_in, error_code_out};
use crate::convert::{ConvertError, ProtoWire, map_opt, map_opt_ref, req};
use crate::validate as v;

impl ProtoWire for ErrorBody {
    type Proto = p::ErrorBody;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ErrorBody {
            code: Some(error_code_out(self.code)?),
            label: Some(self.label.clone()),
            build: Some(self.build.clone()),
            retry_after_s: self.retry_after_s,
            notice: map_opt_ref(self.notice.as_ref(), Notice::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::error_body(&wire)?;
        Ok(Self {
            code: error_code_in(req(wire.code, "ErrorBody.code")?)?,
            label: req(wire.label, "ErrorBody.label")?,
            build: req(wire.build, "ErrorBody.build")?,
            retry_after_s: wire.retry_after_s,
            notice: map_opt(wire.notice, Notice::from_proto)?,
        })
    }
}
