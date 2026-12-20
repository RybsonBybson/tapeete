import { Toaster as Sonner, toast } from "sonner";

type ToasterProps = React.ComponentProps<typeof Sonner>;

const Toaster = ({ ...props }: ToasterProps) => {
  return (
    <Sonner
      theme="dark"
      position="bottom-right"
      offset={20}
      gap={10}
      toastOptions={{
        style: {
          background: "#1C202B",
          border: "1px solid #2B3142",
          color: "#F4F6FB",
          borderRadius: "18px",
          fontFamily: "inherit",
          boxShadow: "0 18px 40px -18px rgba(0,0,0,0.7)",
        },
        classNames: {
          description: "!text-[#9AA3B5]",
          actionButton: "!bg-cobalt !text-white !rounded-full",
          cancelButton: "!bg-surface-3 !text-ink-muted !rounded-full",
        },
      }}
      {...props}
    />
  );
};

export { Toaster, toast };
