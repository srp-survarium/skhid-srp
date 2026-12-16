package
{
   import flash.text.TextFieldAutoSize;
   import survarium.friends.SquadListRender;

   public dynamic class SrvSquadSideRenderer extends SquadListRender
   {
      public function SrvSquadSideRenderer()
      {
         super();
         preventAutosizing = true;
         addFrameScript(9,stop,19,stop,29,stop,39,stop,49,stop,59,stop,
                        69,stop,79,stop,89,stop,99,stop,109,stop,119,stop);
      }

      override protected function updateText() : void
      {
         super.updateText();
         if(!_data) return;
         // An unready guest can use the whole row. Reserve space for the
         // leader's star or the ready tick only when that icon is present.
         var left:int = leadIcon.visible ? 20 : iconReady.visible ? 26 : 2;
         var available:int = 77 - left;
         readyText.wordWrap = readyText.multiline = false;
         readyText.autoSize = TextFieldAutoSize.LEFT;
         readyText.scaleX = Math.min(1,available / (readyText.textWidth + 4));
         readyText.x = left + Math.max(0,Math.round((available - readyText.width) / 2));
         readyText.textColor = _data.ready ? 0xb9c99b : 0xd4b698;
      }
   }
}
