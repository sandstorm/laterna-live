/** A change that interrupts the show, as it is asked about before it is sent. */
export interface Interruption {
  readonly question: string;
  /** what happens, a sentence each */
  readonly effects: readonly string[];
  /** the interrupted MEs that are on air now */
  readonly onAir: readonly string[];
  /** what the button says that does it */
  readonly confirm: string;
}
