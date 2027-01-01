import type { ReactNode } from "react";

export function IconButton(props: {
  title: string; onClick?: () => void; disabled?: boolean; active?: boolean;
  children: ReactNode; label?: string; danger?: boolean;
}) {
  return (
    <button
      type="button"
      className={`icon-btn${props.active ? " is-active" : ""}${props.danger ? " is-danger" : ""}`}
      title={props.title}
      aria-label={props.title}
      aria-pressed={props.active ?? undefined}
      disabled={props.disabled}
      onClick={props.onClick}
    >
      {props.children}
      {props.label ? <span className="icon-btn-label">{props.label}</span> : null}
    </button>
  );
}

export function Toggle(props: { checked: boolean; onChange: (v: boolean) => void; label: string; hint?: string }) {
  return (
    <label className="toggle-row">
      <span className="toggle-text">
        <span>{props.label}</span>
        {props.hint ? <small>{props.hint}</small> : null}
      </span>
      <button
        type="button" role="switch" aria-checked={props.checked} aria-label={props.label}
        className={`toggle${props.checked ? " on" : ""}`}
        onClick={() => props.onChange(!props.checked)}
      >
        <span className="toggle-knob" />
      </button>
    </label>
  );
}

export function Slider(props: {
  label: string; value: number; min: number; max: number; step: number;
  onChange: (v: number) => void; format?: (v: number) => string;
}) {
  return (
    <label className="slider-row">
      <span className="slider-head">
        <span>{props.label}</span>
        <span className="slider-value">{props.format ? props.format(props.value) : props.value}</span>
      </span>
      <input
        type="range" min={props.min} max={props.max} step={props.step} value={props.value}
        aria-label={props.label}
        onChange={(e) => props.onChange(Number(e.target.value))}
      />
    </label>
  );
}

export function SelectRow(props: {
  label: string; value: string; options: { value: string; label: string }[];
  onChange: (v: string) => void;
}) {
  return (
    <label className="select-row">
      <span>{props.label}</span>
      <select value={props.value} onChange={(e) => props.onChange(e.target.value)}>
        {props.options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
      </select>
    </label>
  );
}

export function Field(props: { label: string; children: ReactNode; hint?: string }) {
  return (
    <div className="field">
      <div className="field-label">{props.label}</div>
      {props.children}
      {props.hint ? <div className="field-hint">{props.hint}</div> : null}
    </div>
  );
}
