import type { ReactNode } from "react";
import * as Label from "@radix-ui/react-label";
import styles from "./Field.module.scss";

interface FieldProps {
  label: string;
  htmlFor?: string;
  hint?: string;
  error?: string;
  children: ReactNode;
}

export function Field({ label, htmlFor, hint, error, children }: FieldProps) {
  return (
    <div className={styles.field}>
      <Label.Root className={styles.label} htmlFor={htmlFor}>
        {label}
      </Label.Root>
      {children}
      {error ? (
        <span className={styles.error}>{error}</span>
      ) : hint ? (
        <span className={styles.hint}>{hint}</span>
      ) : null}
    </div>
  );
}
