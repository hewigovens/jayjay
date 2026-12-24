import { useId } from "react";
import { Dialog } from "@jayjay/review-web/react";
import { diffThemes } from "@jayjay/review-web/themes";
import type { Labels } from "@jayjay/review-web/types";
import {
  diffFontRange,
  interfaceFontRange,
  type AppearanceSettings,
} from "../../AppearanceSettings";
import { AutoAppearanceIcon, DarkAppearanceIcon, LightAppearanceIcon } from "../icons";
import { AppearanceSelect } from "./AppearanceSelect";
import { FontSizeStepper } from "./FontSizeStepper";

export function AppearanceDialog({
  labels,
  themes,
  select,
  onClose,
}: {
  labels: Labels;
  themes: AppearanceSettings;
  select: (themes: AppearanceSettings) => void;
  onClose: () => void;
}) {
  const group = useId();
  return (
    <Dialog className="diff-theme-picker" label={labels.appearance} onClose={onClose}>
      <h2>{labels.appearance}</h2>
      <fieldset className="appearance-options" aria-label={labels.appearance}>
        {(
          [
            ["system", labels.appearanceSystem, AutoAppearanceIcon],
            ["light", labels.appearanceLight, LightAppearanceIcon],
            ["dark", labels.appearanceDark, DarkAppearanceIcon],
          ] as const
        ).map(([appearance, label, AppearanceIcon]) => (
          <label key={appearance}>
            <input
              type="radio"
              name={group}
              value={appearance}
              checked={(themes.appearance ?? "system") === appearance}
              onChange={() => select({ ...themes, appearance })}
            />
            <span>
              <AppearanceIcon />
              {label}
            </span>
          </label>
        ))}
      </fieldset>
      {(["light", "dark"] as const).map((side) => (
        <AppearanceSelect
          key={side}
          label={side === "dark" ? labels.darkTheme : labels.lightTheme}
          value={themes[side]}
          onChange={(value) => select({ ...themes, [side]: value })}
          options={diffThemes
            .filter((theme) => theme.dark === (side === "dark"))
            .map((theme) => ({
              value: theme.id,
              label:
                theme.id === "jayjay-light"
                  ? labels.jayjayLight
                  : theme.id === "jayjay-dark"
                    ? labels.jayjayDark
                    : theme.name,
            }))}
        />
      ))}
      <section className="font-settings" aria-labelledby={`${group}-font`}>
        <h2 id={`${group}-font`}>{labels.fontSection}</h2>
        <FontSizeStepper
          label={labels.fontInterface}
          value={themes.interfaceFontSize}
          {...interfaceFontRange}
          labels={labels}
          onChange={(interfaceFontSize) => select({ ...themes, interfaceFontSize })}
        />
        <FontSizeStepper
          label={labels.fontDiff}
          value={themes.fontSize}
          {...diffFontRange}
          labels={labels}
          onChange={(fontSize) => select({ ...themes, fontSize })}
        />
      </section>
      <form method="dialog">
        <button className="diff-theme-close">{labels.close}</button>
      </form>
    </Dialog>
  );
}
