import type { SVGProps } from "react";

/** The Aegis monogram: a brass shield inside a deco octagon with a signal spark. */
export function BrandMark(props: SVGProps<SVGSVGElement>) {
  return (
    <svg viewBox="0 0 40 40" fill="none" aria-hidden="true" focusable="false" {...props}>
      <path d="M20 2.5l14 7v13.6l-14 7-14-7V9.5z" stroke="currentColor" strokeWidth="1.1" opacity="0.75" />
      <path d="M20 6.5l10 5v10l-10 5-10-5v-10z" stroke="currentColor" strokeWidth="0.7" opacity="0.4" />
      <path d="M13.4 25.2l6.6-12.4 6.6 12.4" stroke="#e0122b" strokeWidth="1.5" strokeLinecap="round" />
      <path d="M16.4 20.6h7.2" stroke="#e0122b" strokeWidth="1.5" strokeLinecap="round" />
      <path d="M20 6.5v4" stroke="currentColor" strokeWidth="0.8" opacity="0.6" />
      <circle cx="20" cy="12.4" r="1.5" fill="#e0122b" />
    </svg>
  );
}
