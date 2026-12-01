use storkv_proto::WireMergeOp;

use crate::grpc::{MergeOp, merge_op};

pub(super) fn merge_op_to_proto(op: WireMergeOp) -> MergeOp {
    let mut message = MergeOp::default();
    match op {
        WireMergeOp::CounterAdd(delta) => {
            message.kind = merge_op::Kind::CounterAdd.into();
            message.i64_value = delta;
        }
        WireMergeOp::Custom(bytes) => {
            message.kind = merge_op::Kind::Custom.into();
            message.data = bytes.to_vec();
        }
        WireMergeOp::AppendBytes { data, max_len } => {
            message.kind = merge_op::Kind::AppendBytes.into();
            message.data = data.to_vec();
            message.max_len = max_len;
        }
        WireMergeOp::MaxI64(value) => {
            message.kind = merge_op::Kind::MaxI64.into();
            message.i64_value = value;
        }
        WireMergeOp::MinI64(value) => {
            message.kind = merge_op::Kind::MinI64.into();
            message.i64_value = value;
        }
        WireMergeOp::BitOr(bits) => {
            message.kind = merge_op::Kind::BitOr.into();
            message.u64_value = bits;
        }
        WireMergeOp::BitAnd(bits) => {
            message.kind = merge_op::Kind::BitAnd.into();
            message.u64_value = bits;
        }
        _ => message.kind = merge_op::Kind::Unspecified.into(),
    }
    message
}
