type SearchReply = (status: number, body: ArrayBuffer) => void;
type Ask = (path: string, reply: SearchReply) => void;

/** Each edit owns its response. Typing, clearing or leaving invalidates older replies. */
export class SearchRequests {
  private generation = 0;

  invalidate(): void {
    this.generation++;
  }

  send(ask: Ask, path: string, reply: SearchReply): void {
    const generation = this.generation;
    ask(path, (status, body) => {
      if (generation === this.generation) {
        reply(status, body);
      }
    });
  }
}
