import { useState } from 'react';

interface ConfirmButtonProps {
  /** What the button says at first. */
  label: string;
  /** What it says once pressed, asking for a second press. */
  confirmLabel: string;
  onConfirm: () => void;
}

/** A button for actions that should not happen on a stray click: it acts on the second press. */
export function ConfirmButton({ label, confirmLabel, onConfirm }: ConfirmButtonProps) {
  const [asking, setAsking] = useState(false);

  return (
    <button
      type="button"
      className={asking ? 'danger' : 'quiet'}
      onBlur={() => {
        setAsking(false);
      }}
      onClick={() => {
        if (asking) {
          onConfirm();
        }

        setAsking(!asking);
      }}
    >
      {asking ? confirmLabel : label}
    </button>
  );
}
