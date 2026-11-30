# Original food output inventory

The reference timeline now resolves an ordinary brewing or cooking order’s original output ledger before advancing game time. A missing or replaced owner, a partial receipt, or an unavailable accounting mode refuses advancement. A lower-ID ledger added after dispatch cannot take over either stock conditions or product credits. New orders started without inventory record that accounting choice. Existing unstamped food orders retain their historical default-ledger behavior. Finite plant-provisions orders keep their own original inventory and consumption receipts.

The regression cases exercise a new competing ledger, same-ID generation replacement, removal, incomplete custody, a ledger introduced during countdown-only work, and historical order replay. This change concerns the deterministic laboratory and the existing finite production and predicate-evidence work tracked by `df-lab-conditional-production-c4p` and `df-predicate-evidence-authority-r7m`.
