import { Icon } from "@jayjay/review-web/react";

interface IconProps {
  size?: number;
}

export const GitHubIcon = ({ size = 14 }: IconProps) => (
  <svg
    className="jj-icon"
    width={size}
    height={size}
    viewBox="0 0 16 16"
    fill="currentColor"
    aria-hidden="true"
  >
    <path
      transform="translate(1.5 1.5) scale(0.8125)"
      d="M8 0c4.42 0 8 3.58 8 8a8.013 8.013 0 0 1-5.45 7.59c-.4.08-.55-.17-.55-.38 0-.27.01-1.13.01-2.2 0-.75-.25-1.23-.54-1.48 1.78-.2 3.65-.88 3.65-3.95 0-.88-.31-1.59-.82-2.15.08-.2.36-1.02-.08-2.12 0 0-.67-.22-2.2.82-.64-.18-1.32-.27-2-.27-.68 0-1.36.09-2 .27-1.53-1.03-2.2-.82-2.2-.82-.44 1.1-.16 1.92-.08 2.12-.51.56-.82 1.28-.82 2.15 0 3.06 1.86 3.75 3.64 3.95-.23.2-.44.55-.51 1.07-.46.21-1.61.55-2.33-.66-.15-.24-.6-.83-1.23-.82-.67.01-.27.38.01.53.34.19.73.9.82 1.13.16.45.68 1.31 2.69.94 0 .67.01 1.3.01 1.49 0 .21-.15.45-.55.38A7.995 7.995 0 0 1 0 8c0-4.42 3.58-8 8-8Z"
    />
  </svg>
);
export const ShareIcon = ({ size }: IconProps) => (
  <Icon size={size} d="M8 10V1.75M5 4.75l3-3 3 3M4.75 7h-2v7h10.5V7h-2" />
);
export const AccountIcon = ({ size }: IconProps) => (
  <Icon
    size={size}
    d="M8 8a2.75 2.75 0 1 0 0-5.5A2.75 2.75 0 0 0 8 8ZM2.75 14a5.25 5.25 0 0 1 10.5 0"
  />
);
export const SignOutIcon = ({ size }: IconProps) => (
  <Icon size={size} d="M6.5 2.5h-3v11h3M10.5 5l3 3-3 3M13.5 8h-7" />
);
export const RefreshIcon = ({ size }: IconProps) => (
  <Icon
    size={size}
    d="M12.9 6.5A5 5 0 0 0 3.5 5M3 2.5V5h2.5M3.1 9.5a5 5 0 0 0 9.4 1.5M13 13.5V11h-2.5"
  />
);
export const SyncIcon = ({ size }: IconProps) => (
  <Icon
    size={size}
    d="M4.5 11.5H4a3 3 0 0 1-.3-6 4.5 4.5 0 0 1 8.6 0 3 3 0 0 1-.3 6h-.5M8 14V7.5M5.5 10 8 7.5 10.5 10"
  />
);
const cloud = "M4 13a3 3 0 0 1-.3-6 4.5 4.5 0 0 1 8.6 0 3 3 0 0 1-.3 6Z";
export const SyncedIcon = ({ size }: IconProps) => (
  <Icon size={size} d={`${cloud}M6 10l1.5 1.5 2.5-2.5`} />
);
export const SyncFailedIcon = ({ size }: IconProps) => (
  <Icon size={size} d={`${cloud}M6.5 8.5l3 3M9.5 8.5l-3 3`} />
);
export const StackIcon = ({ size }: IconProps) => (
  <Icon size={size} d="M8 2l6 3-6 3-6-3 6-3ZM2 8l6 3 6-3M2 11l6 3 6-3" />
);
export const ApprovedIcon = ({ size }: IconProps) => <Icon size={size} d="M3 8.5 6.5 12 13 4.5" />;
export const ChangesRequestedIcon = ({ size }: IconProps) => (
  <Icon size={size} d="M8 1.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13ZM8 4.5v4M8 11h.01" />
);
export const MergedIcon = ({ size }: IconProps) => (
  <Icon
    size={size}
    d="M4.5 5.5a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3ZM4.5 13.5a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3ZM11.5 10.5a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3ZM4.5 5.5v5M4.5 5.5c0 2.5 2 3.5 5.5 3.5"
  />
);
export const ClosedIcon = ({ size }: IconProps) => (
  <Icon
    size={size}
    d="M8 1.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13ZM5.75 5.75l4.5 4.5M10.25 5.75l-4.5 4.5"
  />
);
export const ArrowIcon = ({ size }: IconProps) => (
  <Icon size={size} d="M2.5 8h11M9 3.5 13.5 8 9 12.5" />
);
export const LinkIcon = ({ size }: IconProps) => (
  <Icon
    size={size}
    d="M6.5 9.5a3 3 0 0 0 4.24 0l2.12-2.12a3 3 0 0 0-4.24-4.24L7.4 4.36M9.5 6.5a3 3 0 0 0-4.24 0L3.14 8.62a3 3 0 0 0 4.24 4.24l1.22-1.22"
  />
);
export const CopyIcon = ({ size }: IconProps) => (
  <Icon size={size} d="M5.5 5.5h7v8h-7v-8ZM3.5 10.5h-1v-8h7v1" />
);
export const ThemeIcon = ({ size }: IconProps) => (
  <Icon
    size={size}
    d="M8 1.5a6.5 6.5 0 1 0 0 13 1.5 1.5 0 0 0 1.1-2.5.8.8 0 0 1 .6-1.3h1.8a3 3 0 0 0 3-3A6.2 6.2 0 0 0 8 1.5ZM4.5 6h.01M7 4h.01M10 4.5h.01M12 7h.01"
  />
);

export const AutoAppearanceIcon = () => (
  <svg className="jj-icon" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
    <circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" strokeWidth="1.4" />
    <path d="M8 2a6 6 0 0 1 0 12Z" fill="currentColor" />
  </svg>
);
export const LightAppearanceIcon = () => (
  <Icon
    size={16}
    d="M8 4.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7ZM8 1v1M8 14v1M1 8h1M14 8h1M3 3l.7.7M12.3 12.3l.7.7M3 13l.7-.7M12.3 3.7 13 3"
  />
);
export const DarkAppearanceIcon = () => (
  <Icon
    size={16}
    d="M6.5 2a6 6 0 1 0 7.5 7.5A5.5 5.5 0 0 1 6.5 2ZM12 1v3M10.5 2.5h3M14 5v2M13 6h2"
  />
);
