import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { KeyboardIcon, ShortcutsDialog, ToolButton } from "@jayjay/review-web/react";
import type { Labels } from "@jayjay/review-web/types";
import type { AppearanceSettings } from "../../AppearanceSettings";
import { MoreIcon, SignOutIcon, ThemeIcon } from "../icons";
import { AppearanceDialog } from "./AppearanceDialog";

interface ReviewMenuProps {
  labels: Labels;
  themes: AppearanceSettings;
  selectTheme: (themes: AppearanceSettings) => void;
  shortcuts: boolean;
  onShortcuts: (open: boolean) => void;
  onSignOut?: () => void;
}

export function ReviewMenu({
  labels,
  themes,
  selectTheme,
  shortcuts,
  onShortcuts,
  onSignOut,
}: ReviewMenuProps) {
  const [open, setOpen] = useState(false);
  const [appearance, setAppearance] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const openedByKeyboard = useRef(false);
  const shortcutsFromMenu = useRef(false);
  const menuId = useId();

  useEffect(() => {
    if (!open) return;
    if (openedByKeyboard.current) {
      openedByKeyboard.current = false;
      menu.current?.querySelector<HTMLButtonElement>('[role="menuitem"]')?.focus();
    } else {
      menu.current?.focus();
    }
    const away = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    addEventListener("pointerdown", away);
    return () => removeEventListener("pointerdown", away);
  }, [open]);

  useEffect(() => {
    if (!shortcuts || !open) return;
    shortcutsFromMenu.current = true;
    setOpen(false);
  }, [shortcuts]);

  const close = () => {
    setOpen(false);
    trigger.current?.focus();
  };

  function onMenuKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      close();
      return;
    }
    if (event.key === "Tab") {
      setOpen(false);
      return;
    }
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const items = [
      ...(menu.current?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? []),
    ];
    if (!items.length) return;
    const current = items.indexOf(document.activeElement as HTMLButtonElement);
    let next: number;
    if (event.key === "Home" || (current < 0 && event.key === "ArrowDown")) next = 0;
    else if (event.key === "End" || (current < 0 && event.key === "ArrowUp"))
      next = items.length - 1;
    else next = (current + (event.key === "ArrowDown" ? 1 : -1) + items.length) % items.length;
    items[next]?.focus();
  }

  return (
    <>
      <div
        className="review-menu"
        ref={root}
        onBlur={(event) => {
          if (event.relatedTarget && !event.currentTarget.contains(event.relatedTarget))
            setOpen(false);
        }}
      >
        <ToolButton
          ref={trigger}
          className="review-menu-trigger"
          label={labels.moreActions}
          aria-haspopup="menu"
          aria-expanded={open}
          aria-controls={open ? menuId : undefined}
          onClick={(event) => {
            openedByKeyboard.current = event.detail === 0;
            setOpen((was) => !was);
          }}
          onKeyDown={(event) => {
            if (event.key === "ArrowDown" && !open) {
              event.preventDefault();
              openedByKeyboard.current = true;
              setOpen(true);
            }
          }}
        >
          <MoreIcon />
        </ToolButton>
        {open && (
          <div
            id={menuId}
            ref={menu}
            className="review-menu-list"
            role="menu"
            tabIndex={-1}
            aria-label={labels.moreActions}
            onKeyDown={onMenuKeyDown}
          >
            <button
              type="button"
              role="menuitem"
              className="review-menu-item"
              onClick={() => {
                setOpen(false);
                setAppearance(true);
              }}
            >
              <ThemeIcon size={16} />
              <span>{labels.appearance}</span>
            </button>
            <button
              type="button"
              role="menuitem"
              className="review-menu-item"
              aria-keyshortcuts="?"
              onClick={() => {
                setOpen(false);
                shortcutsFromMenu.current = true;
                onShortcuts(true);
              }}
            >
              <KeyboardIcon size={16} />
              <span>{labels.shortcuts}</span>
            </button>
            {onSignOut && (
              <>
                <hr className="review-menu-divider" />
                <button
                  type="button"
                  role="menuitem"
                  className="review-menu-item"
                  onClick={() => {
                    close();
                    onSignOut();
                  }}
                >
                  <SignOutIcon size={16} />
                  <span>{labels.pullSignOut}</span>
                </button>
              </>
            )}
          </div>
        )}
      </div>
      {appearance && (
        <AppearanceDialog
          labels={labels}
          themes={themes}
          select={selectTheme}
          onClose={() => {
            setAppearance(false);
            trigger.current?.focus();
          }}
        />
      )}
      {shortcuts && (
        <ShortcutsDialog
          labels={labels}
          onClose={() => {
            onShortcuts(false);
            if (shortcutsFromMenu.current) {
              shortcutsFromMenu.current = false;
              trigger.current?.focus();
            }
          }}
        />
      )}
    </>
  );
}
