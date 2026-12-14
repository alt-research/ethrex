"""Offline checks for the loopback pairing harnesses."""

import hashlib
import unittest
from unittest.mock import Mock, patch

from hegota import request_hash
from paired import execution_head


class PairingTests(unittest.TestCase):
    def test_head_may_lag_forkchoice(self):
        read = Mock(side_effect=[{"number": "0x23"}, {"number": "0x24"}])
        with patch("paired.time.sleep"):
            self.assertEqual(execution_head(read, 36, True)["number"], "0x24")
        self.assertEqual(read.call_count, 2)

    def test_contiguous_audit_rejects_persistent_gap_or_overshoot(self):
        for number in ("0x23", "0x25"):
            with self.subTest(number=number), self.assertRaises(RuntimeError):
                execution_head(
                    lambda number=number: {"number": number}, 36, True, timeout=0
                )

    def test_normal_observation_allows_missed_slots(self):
        head = {"number": "0x23"}
        self.assertIs(execution_head(lambda: head, 36, False), head)

    def test_ordered_request_commitment(self):
        self.assertEqual(request_hash([]), "0x" + hashlib.sha256(b"").hexdigest())
        validator = bytes([5]) + bytes(140)
        builder = bytes([6]) + bytes(104)
        self.assertNotEqual(
            request_hash([validator, builder]), request_hash([builder, validator])
        )
        self.assertNotEqual(
            request_hash([validator, builder]), request_hash([validator + builder])
        )


if __name__ == "__main__":
    unittest.main()
