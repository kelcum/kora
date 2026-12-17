import { motion } from "motion/react";
import saturn from "../../assets/kora-saturn.png";

export function Logo({ size = 22, reveal = false }: { size?: number; reveal?: boolean }) {
  const style = { width: size, height: size, flex: "none" as const, display: "block", userSelect: "none" as const };
  if (!reveal) return <img src={saturn} alt="" aria-hidden draggable={false} style={style} />;
  return (
    <motion.img
      src={saturn}
      alt=""
      aria-hidden
      draggable={false}
      style={style}
      initial={{ opacity: 0, scale: 0.6, rotate: -24 }}
      animate={{ opacity: 1, scale: 1, rotate: 0 }}
      transition={{ type: "spring", stiffness: 170, damping: 16, delay: 0.05 }}
    />
  );
}
