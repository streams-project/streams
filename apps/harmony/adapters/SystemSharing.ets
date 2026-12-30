// The system's share sheet, from @kit.ShareKit, and the app a web page or a mail opens in. Both need the ability's own context, which the page
// that builds this holds.
import { common } from '@kit.AbilityKit';
import { uniformTypeDescriptor } from '@kit.ArkData';
import { systemShare } from '@kit.ShareKit';
import { Sharing } from '../ports/Ports';

export class SystemSharing implements Sharing {
  private readonly context: () => common.UIAbilityContext;

  constructor(context: () => common.UIAbilityContext) {
    this.context = context;
  }

  text(words: string): void {
    const data = new systemShare.SharedData({
      utd: uniformTypeDescriptor.UniformDataType.PLAIN_TEXT,
      content: words,
    });
    new systemShare.ShareController(data).show(this.context(), {
      selectionMode: systemShare.SelectionMode.SINGLE,
      previewMode: systemShare.SharePreviewMode.DEFAULT,
    }).catch(() => {
      // A sheet the system would not open leaves the page as it was.
    });
  }

  readonly open = (address: string): void => {
    this.context().openLink(address).catch(() => {
      // A device with no app for it leaves the page as it was.
    });
  };
}
