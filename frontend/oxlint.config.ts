import cloudflare from "@cloudflare/oxlint-config";
import { defineConfig } from "oxlint";

export default defineConfig({
  extends: [cloudflare],
  env: cloudflare.env,
  ignorePatterns: [...(cloudflare.ignorePatterns ?? []), "out/**", ".next/**", "next-env.d.ts"],
  options: { typeCheck: false },
  rules: {
    "react/react-in-jsx-scope": "off",
    "typescript/no-misused-promises": ["error", { checksVoidReturn: { attributes: false } }],
    "typescript/no-unsafe-type-assertion": "off",
    "@nkzw/no-instanceof": "off",
    "quality/no-unknown-returns": "off",
    "quality/no-unsafe-dictionary-type": "off",
    "quality/no-chained-type-assertions": "off",
  },
});
