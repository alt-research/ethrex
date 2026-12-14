// Explicit private D04 profile, not published EIP contract bytecode.
// slot 4 is the immutable network genesis_validators_root; records start at 8.
object "OrbitRequestQueue023" {
  code {
    function fail() { revert(0, 0) }
    function plus(a, b) -> c { c := add(a, b) if lt(c, a) { fail() } }
    function times(a, b) -> c {
      c := mul(a, b)
      if and(iszero(iszero(a)), iszero(eq(div(c, a), b))) { fail() }
    }
    function fee() -> f {
      let excess := sload(0)
      if eq(excess, not(0)) { fail() }
      let accum := 17
      let output := 0
      for { let i := 1 } accum { i := plus(i, 1) } {
        output := plus(output, accum)
        accum := div(times(accum, excess), times(17, i))
      }
      f := div(output, 17)
    }
    if iszero(sload(4)) { fail() }
    switch eq(caller(), 0xfffffffffffffffffffffffffffffffffffffffe)
    case 1 {
      if callvalue() { fail() }
      let head := sload(2)
      let tail := sload(3)
      if lt(tail, head) { fail() }
      let count := sub(tail, head)
      if gt(count, MAX_DRAIN) { count := MAX_DRAIN }
      for { let i := 0 } lt(i, count) { i := add(i, 1) } {
        let base := plus(8, times(add(head, i), WORDS))
        for { let j := 0 } lt(j, WORDS) { j := add(j, 1) } {
          mstore(add(mul(i, RECORD_BYTES), mul(j, 32)), sload(add(base, j)))
          sstore(add(base, j), 0)
        }
      }
      head := add(head, count)
      switch eq(head, tail)
      case 1 { sstore(2, 0) sstore(3, 0) }
      default { sstore(2, head) }
      let excess := sload(0)
      if eq(excess, not(0)) { excess := 0 }
      excess := plus(excess, sload(1))
      switch gt(excess, TARGET)
      case 1 { excess := sub(excess, TARGET) }
      default { excess := 0 }
      if calldatasize() { excess := not(0) }
      sstore(0, excess)
      sstore(1, 0)
      return(0, mul(count, RECORD_BYTES))
    }
    default {
      switch calldatasize()
      case 0 {
        if callvalue() { fail() }
        mstore(0, fee())
        return(0, 32)
      }
      default {
        if iszero(eq(calldatasize(), add(RECORD_BYTES, 1894))) { fail() }
        if lt(callvalue(), fee()) { fail() }
        let head := sload(2)
        let tail := sload(3)
        if or(lt(tail, head), iszero(lt(sub(tail, head), 4096))) { fail() }
        if iszero(or(calldataload(0), shr(224, calldataload(32)))) { fail() }
        // keccak256(domain || chainid_BE32 || address_BE32 || GVR32 || record)
        mstore(0, OWNERSHIP_DOMAIN)
        mstore(32, chainid())
        mstore(64, address())
        mstore(96, sload(4))
        calldatacopy(128, 0, RECORD_BYTES)
        let message := keccak256(0, add(128, RECORD_BYTES))
        calldatacopy(0, 0, 36)
        mstore(36, message)
        mstore(68, 0) // SDK023 message pads its 32-byte root with four zero bytes.
        calldatacopy(72, RECORD_BYTES, 1894)
        if iszero(staticcall(150000, 0x85a4, 0, 1966, 0x1000, 32)) { fail() }
        if iszero(and(eq(returndatasize(), 32), eq(mload(0x1000), 1))) { fail() }
        let base := plus(8, times(tail, WORDS))
        for { let i := 0 } lt(i, WORDS) { i := add(i, 1) } {
          let word := calldataload(mul(i, 32))
          if eq(i, sub(WORDS, 1)) { word := shl(PAD_BITS, shr(PAD_BITS, word)) }
          sstore(plus(base, i), word)
        }
        sstore(3, plus(tail, 1))
        sstore(1, plus(sload(1), 1))
        calldatacopy(0, 0, RECORD_BYTES)
        log0(0, RECORD_BYTES)
        stop()
      }
    }
  }
}
