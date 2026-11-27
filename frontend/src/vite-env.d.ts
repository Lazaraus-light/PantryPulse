/// <reference types="vite/client" />

import type React from "react";

// React 19 reads intrinsic elements from the `react` module's JSX namespace.
declare module "react" {
  namespace JSX {
    interface IntrinsicElements {
      "altcha-widget": React.DetailedHTMLProps<
        React.HTMLAttributes<HTMLElement> & {
          challenge?: string;
          name?: string;
          type?: string;
        },
        HTMLElement
      >;
    }
  }
}

export {};
