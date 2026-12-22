import { AnimatePresence, motion } from "motion/react";
import { X } from "lucide-react";
import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";
import { cx } from "../../lib/format";
import { IconButton } from "./Button";

const FOCUSABLE = 'a[href], button, input, select, textarea, video[controls], [tabindex]';

function focusables(root: HTMLElement | null) {
  return [...(root?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? [])].filter(
    (el) => el.tabIndex >= 0 && !el.matches(":disabled") && el.checkVisibility(),
  );
}

function giveBackFocus(root: HTMLElement | null, target: HTMLElement | null) {
  const active = document.activeElement;
  if (active && active !== document.body && !root?.contains(active)) return;
  if (target?.isConnected) target.focus({ preventScroll: true });
}

const trail: HTMLElement[] = [];
window.addEventListener("focusin", (e) => {
  trail.push(e.target as HTMLElement);
  if (trail.length > 20) trail.shift();
});

const layers: symbol[] = [];
const popovers = new Set<() => void>();

function useLayer(open: boolean, onKey: (e: KeyboardEvent) => void) {
  const handler = useRef(onKey);
  useLayoutEffect(() => {
    handler.current = onKey;
  });
  useEffect(() => {
    if (!open) return;
    const layer = Symbol();
    layers.push(layer);
    const listen = (e: KeyboardEvent) => {
      if (!e.defaultPrevented && layers[layers.length - 1] === layer) handler.current(e);
    };
    window.addEventListener("keydown", listen);
    return () => {
      layers.splice(layers.indexOf(layer), 1);
      window.removeEventListener("keydown", listen);
    };
  }, [open]);
}

interface ModalProps {
  open: boolean;
  onClose: () => void;
  title?: ReactNode;
  description?: ReactNode;
  icon?: ReactNode;
  iconTone?: "accent" | "danger" | "warning";
  size?: "md" | "wide" | "xl";
  footer?: ReactNode;
  dismissable?: boolean;
  children?: ReactNode;
}

export function Modal({
  open,
  onClose,
  title,
  description,
  icon,
  iconTone = "accent",
  size = "md",
  footer,
  dismissable = true,
  children,
}: ModalProps) {
  const ref = useRef<HTMLDivElement>(null);
  const titleId = useId();

  useLayer(open, (e) => {
    if (e.key === "Escape" && dismissable) {
      e.preventDefault();
      onClose();
    }
    if (e.key !== "Tab") return;
    const list = focusables(ref.current);
    const active = document.activeElement;
    const inside = ref.current?.contains(active) && active !== ref.current;
    if (inside && active !== list[e.shiftKey ? 0 : list.length - 1]) return;
    e.preventDefault();
    (list[e.shiftKey ? list.length - 1 : 0] ?? ref.current)?.focus();
  });

  useEffect(() => {
    if (!open) return;
    const root = ref.current;
    const before = trail.filter((e) => !root?.contains(e));
    for (const close of popovers) close();
    const t = window.setTimeout(() => {
      if (!root || root.contains(document.activeElement)) return;
      const el = [...root.querySelectorAll<HTMLElement>("[data-autofocus], input, button:not([data-modal-close])")].find((e) => !e.matches(":disabled"));
      (el ?? root).focus();
    }, 60);
    return () => {
      window.clearTimeout(t);
      giveBackFocus(root, before.filter((e) => e.isConnected).pop() ?? null);
    };
  }, [open]);

  return createPortal(
    <AnimatePresence>
      {open && (
        <motion.div
          className="modal-scrim"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.18 }}
          onPointerDown={(e) => {
            if (e.target === e.currentTarget && dismissable) onClose();
          }}
        >
          <motion.div
            ref={ref}
            role="dialog"
            aria-modal="true"
            aria-labelledby={title ? titleId : undefined}
            tabIndex={-1}
            className={cx("modal glass", size !== "md" && `modal--${size}`)}
            initial={{ opacity: 0, scale: 0.96, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.98, y: 6 }}
            transition={{ type: "spring", stiffness: 420, damping: 34, mass: 0.8 }}
          >
            {(title || icon) && (
              <div className="modal-head">
                {icon && <div className={cx("modal-icon", iconTone !== "accent" && `modal-icon--${iconTone}`)}>{icon}</div>}
                <div className="grow">
                  {title && <h2 id={titleId}>{title}</h2>}
                  {description && <p>{description}</p>}
                </div>
                {dismissable && (
                  <IconButton label="Close" tip={false} onClick={onClose} data-modal-close>
                    <X />
                  </IconButton>
                )}
              </div>
            )}
            {children && <div className="modal-body">{children}</div>}
            {footer && <div className="modal-foot">{footer}</div>}
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}

interface PopoverProps {
  anchor: RefObject<HTMLElement | null>;
  open: boolean;
  onClose: () => void;
  align?: "start" | "end";
  width?: number | "anchor";
  className?: string;
  takeFocus?: boolean;
  children: ReactNode;
}

export function Popover({ anchor, open, onClose, align = "start", width, className, takeFocus = true, children }: PopoverProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ top: number; left: number; width?: number; maxHeight: number; up: boolean } | null>(null);

  const place = useCallback(() => {
    const a = anchor.current;
    if (!a) return;
    const r = a.getBoundingClientRect();
    const w = width === "anchor" ? r.width : width;
    const vh = window.innerHeight;
    const below = vh - r.bottom - 12;
    const above = r.top - 12;
    const up = below < 220 && above > below;
    const maxHeight = Math.min(360, Math.max(120, up ? above : below));
    const popW = w ?? 220;
    let left = align === "end" ? r.right - popW : r.left;
    left = Math.max(8, Math.min(left, window.innerWidth - popW - 8));
    setPos({ top: up ? r.top - 6 : r.bottom + 6, left, width: w, maxHeight, up });
  }, [anchor, align, width]);

  useLayoutEffect(() => {
    if (open) place();
  }, [open, place]);

  useLayer(open, (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    }
    const active = document.activeElement;
    const inside = ref.current?.contains(active);
    if (e.key === "ArrowDown" && takeFocus && !inside) {
      e.preventDefault();
      focusables(ref.current)[0]?.focus();
    }
    if (e.key !== "Tab") return;
    if (!inside) return onClose();
    const list = focusables(ref.current);
    if (takeFocus && active !== ref.current && active !== list[e.shiftKey ? 0 : list.length - 1]) return;
    e.preventDefault();
    onClose();
  });

  useEffect(() => {
    if (!open) return;
    popovers.add(onClose);
    return () => void popovers.delete(onClose);
  }, [open, onClose]);

  const shown = open && !!pos;
  useEffect(() => {
    if (!shown) return;
    if (takeFocus && anchor.current?.matches(":focus-visible")) focusables(ref.current)[0]?.focus({ preventScroll: true });
    return () => giveBackFocus(ref.current, anchor.current);
  }, [shown, anchor, takeFocus]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      const t = e.target as Node;
      if (ref.current?.contains(t) || anchor.current?.contains(t)) return;
      onClose();
    };
    window.addEventListener("pointerdown", onDown, true);
    window.addEventListener("resize", place);
    return () => {
      window.removeEventListener("pointerdown", onDown, true);
      window.removeEventListener("resize", place);
    };
  }, [open, onClose, anchor, place]);

  return createPortal(
    <AnimatePresence>
      {open && pos && (
        <motion.div
          ref={ref}
          className={cx("popover glass", className)}
          style={{
            top: pos.up ? undefined : pos.top,
            bottom: pos.up ? window.innerHeight - pos.top : undefined,
            left: pos.left,
            width: pos.width,
            maxHeight: pos.maxHeight,
            transformOrigin: pos.up ? "bottom" : "top",
          }}
          initial={{ opacity: 0, scale: 0.97, y: pos.up ? 4 : -4 }}
          animate={{ opacity: 1, scale: 1, y: 0 }}
          exit={{ opacity: 0, scale: 0.98, transition: { duration: 0.1 } }}
          transition={{ type: "spring", stiffness: 520, damping: 36 }}
        >
          {children}
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}

export interface MenuItem {
  label: string;
  icon?: ReactNode;
  onSelect: () => void;
  danger?: boolean;
  disabled?: boolean;
  separatorBefore?: boolean;
}

export function Menu({
  trigger,
  items,
  align = "end",
}: {
  trigger: (props: { ref: RefObject<HTMLButtonElement | null>; onClick: () => void; open: boolean }) => ReactNode;
  items: MenuItem[];
  align?: "start" | "end";
}) {
  const ref = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    ref.current?.setAttribute("aria-haspopup", "menu");
    ref.current?.setAttribute("aria-expanded", String(open));
  }, [open]);

  const onKeyDown = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") return;
    e.stopPropagation();
    if (e.key === "Tab") {
      e.preventDefault();
      setOpen(false);
      return;
    }
    const list = focusables(e.currentTarget);
    const at = list.indexOf(document.activeElement as HTMLElement);
    const to = { ArrowDown: at + 1, ArrowUp: at < 0 ? -1 : at - 1, Home: 0, End: -1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    list.at(to >= list.length ? 0 : to)?.focus();
  };

  return (
    <>
      {trigger({ ref, onClick: () => setOpen((o) => !o), open })}
      <Popover anchor={ref} open={open} onClose={() => setOpen(false)} align={align} width={210}>
        <div role="menu" onKeyDown={onKeyDown}>
          {items.map((item, i) => (
            <div key={i} role="none">
              {item.separatorBefore && <div className="menu-sep" role="separator" />}
              <button
                role="menuitem"
                className={cx("menu-item", item.danger && "menu-item--danger")}
                disabled={item.disabled}
                onClick={() => {
                  setOpen(false);
                  item.onSelect();
                }}
              >
                {item.icon}
                {item.label}
              </button>
            </div>
          ))}
        </div>
      </Popover>
    </>
  );
}

export function ConfirmDialog({
  open,
  title,
  description,
  confirmLabel = "Confirm",
  danger,
  icon,
  onConfirm,
  onClose,
  busy,
  children,
}: {
  open: boolean;
  title: string;
  description?: ReactNode;
  confirmLabel?: string;
  danger?: boolean;
  icon?: ReactNode;
  onConfirm: () => void;
  onClose: () => void;
  busy?: boolean;
  children?: ReactNode;
}) {
  return (
    <Modal
      open={open}
      onClose={onClose}
      title={title}
      description={description}
      icon={icon}
      iconTone={danger ? "danger" : "accent"}
      footer={
        <>
          <button className="btn btn--ghost" onClick={onClose}>
            Cancel
          </button>
          <button className={cx("btn", danger ? "btn--danger" : "btn--primary")} onClick={onConfirm} disabled={busy} data-autofocus>
            {busy && <span className="btn-spinner" />}
            {confirmLabel}
          </button>
        </>
      }
    >
      {children}
    </Modal>
  );
}
