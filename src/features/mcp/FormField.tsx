// One labelled field of screens 82c and 83: the label, the input, and under it a hint or what is wrong.

import { useId, type InputHTMLAttributes, type ReactNode } from 'react';
import './server-form.css';

export interface FormFieldProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'onChange' | 'className'> {
  label: string;
  value: string;
  onChange: (value: string) => void;
  error?: string;
  hint?: ReactNode;
  mono?: boolean;
  /** Hidden as it is typed. */
  secret?: boolean;
  /** Under the message, e.g. the ways out of a refusal. */
  children?: ReactNode;
}

export default function FormField({ label, value, onChange, error, hint, mono, secret, children, ...input }: FormFieldProps): JSX.Element {
  const id = useId();
  const noteId = useId();
  const note = error ?? hint;
  return (
    <div className="mcp-form__field">
      <label className="mcp-form__label" htmlFor={id}>
        {label}
      </label>
      <input
        {...input}
        id={id}
        type={secret ? 'password' : 'text'}
        className={mono ? 'settings-input settings-input--mono mcp-form__input' : 'settings-input mcp-form__input'}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        // `new-password`: no password manager offers to save it, or fills in another one.
        autoComplete={secret ? 'new-password' : 'off'}
        spellCheck={false}
        aria-invalid={error !== undefined || undefined}
        aria-describedby={note ? noteId : undefined}
      />
      {note && (
        <span id={noteId} className={error ? 'mcp-form__hint mcp-form__hint--error' : 'mcp-form__hint'}>
          {note}
        </span>
      )}
      {children}
    </div>
  );
}
