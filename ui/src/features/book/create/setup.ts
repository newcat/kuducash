/**
 * The setup flow's steps (FEAT-BOOK-CREATE 2). The book is created at the end of
 * `protection`; `recovery` follows only for a protected book and has no number of its own.
 */
/** `file` in the folder `dir`, with the folder's own separator. */
export function joinPath(dir: string, file: string): string {
  const sep = dir.includes('\\') && !dir.includes('/') ? '\\' : '/'
  return dir.endsWith(sep) ? dir + file : dir + sep + file
}

export type Step = 'book' | 'protection' | 'recovery' | 'accounts' | 'categories'

export interface SetupContext {
  /** A recovery key came back from creation, so the recovery-key step is due. */
  recoveryKey: boolean
  /** Step 3's command succeeded. */
  accountsCreated: boolean
}

/** The step after `step`, or `null` when the flow is finished. */
export function next(step: Step, ctx: SetupContext): Step | null {
  switch (step) {
    case 'book':
      return 'protection'
    case 'protection':
      return ctx.recoveryKey ? 'recovery' : 'accounts'
    case 'recovery':
      return 'accounts'
    case 'accounts':
      return 'categories'
    case 'categories':
      return null
  }
}

/**
 * Whether Back is offered (plan decision 12): never across a step whose work was saved,
 * so Continue can't create the book or its accounts twice.
 */
export function canGoBack(step: Step, ctx: SetupContext): boolean {
  switch (step) {
    case 'protection':
      return true
    case 'categories':
      return !ctx.accountsCreated
    default:
      return false
  }
}

/** The step before `step`, where Back goes. */
export function previous(step: Step): Step | null {
  if (step === 'protection') return 'book'
  if (step === 'categories') return 'accounts'
  return null
}

/** "Step n of 4"; the recovery-key step still counts as step 2. */
export function stepNumber(step: Step): 1 | 2 | 3 | 4 {
  switch (step) {
    case 'book':
      return 1
    case 'protection':
    case 'recovery':
      return 2
    case 'accounts':
      return 3
    case 'categories':
      return 4
  }
}

/** Whether leaving now creates nothing (FEAT-BOOK-CREATE 2.1: Esc and Cancel). */
export function beforeCreation(step: Step): boolean {
  return step === 'book' || step === 'protection'
}
