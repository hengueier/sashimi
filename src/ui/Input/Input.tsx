import type {
  InputHTMLAttributes,
  SelectHTMLAttributes,
  TextareaHTMLAttributes,
} from "react";
import styles from "./Input.module.scss";

export interface InputProps extends InputHTMLAttributes<HTMLInputElement> {
  invalid?: boolean;
}

export function Input({ invalid = false, className, ...rest }: InputProps) {
  const classes = [styles.input, invalid ? styles.invalid : "", className]
    .filter(Boolean)
    .join(" ");
  return <input className={classes} {...rest} />;
}

export interface TextareaProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
  invalid?: boolean;
}

export function Textarea({ invalid = false, className, ...rest }: TextareaProps) {
  const classes = [styles.textarea, invalid ? styles.invalid : "", className]
    .filter(Boolean)
    .join(" ");
  return <textarea className={classes} {...rest} />;
}

export interface SelectProps extends SelectHTMLAttributes<HTMLSelectElement> {
  invalid?: boolean;
}

export function Select({ invalid = false, className, children, ...rest }: SelectProps) {
  const classes = [styles.select, invalid ? styles.invalid : "", className]
    .filter(Boolean)
    .join(" ");
  return (
    <select className={classes} {...rest}>
      {children}
    </select>
  );
}
