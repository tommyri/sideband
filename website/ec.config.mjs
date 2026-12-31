import { defineEcConfig } from '@astrojs/starlight/expressive-code'
import { readFileSync } from 'node:fs'
import { version } from './version.mjs'

export default defineEcConfig({
  // In a code block, @VERSION@ becomes the current version, and a block with only
  // @FILE path@ becomes that file from the repository.
  plugins: [{
    name: 'sideband',
    hooks: {
      preprocessCode: ({ codeBlock }) => {
        const file = codeBlock.code.match(/^@FILE (.+)@$/)?.[1]
        if (file) {
          const text = readFileSync(new URL(`../${file}`, import.meta.url), 'utf8').trimEnd().split('\n')
          codeBlock.deleteLine(0)
          codeBlock.insertLines(0, text)
        }
        for (const line of codeBlock.getLines()) {
          const at = line.text.indexOf('@VERSION@')
          if (at >= 0) line.editText(at, at + '@VERSION@'.length, version)
        }
      },
    },
  }],
  styleOverrides: { borderRadius: '10px', codeFontSize: '0.86rem' },
})
