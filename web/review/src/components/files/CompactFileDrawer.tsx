/** @jsxRuntime automatic */
import { useRef } from "react";
import { Dialog } from "../Dialog";
import { FileColumn, type FileColumnProps } from "./FileColumn";
export function CompactFileDrawer({
  open,
  close,
  jump,
  ...column
}: Omit<FileColumnProps, "select"> & {
  open: boolean;
  close: () => void;
  jump: (index: number) => void;
}) {
  const picked = useRef<number | null>(null);
  return (
    <Dialog
      className="jj-file-drawer"
      label={column.labels.files}
      open={open}
      onClose={() => {
        close();
        // Jump after the dialog restores focus to its button.
        if (picked.current !== null) jump(picked.current);
        picked.current = null;
      }}
    >
      {open && (
        <FileColumn
          {...column}
          select={(index) => {
            picked.current = index;
            close();
          }}
        />
      )}
    </Dialog>
  );
}
