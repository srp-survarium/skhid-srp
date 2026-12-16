package
{
   import flash.text.TextFormat;
   import survarium.buttons.ClanInviteRenderer;
   import survarium.controls.PlayerInfo;

   public dynamic class SrvClanInviteRenderer extends ClanInviteRenderer
   {
      public function SrvClanInviteRenderer()
      {
         super();
         preventAutosizing = true;
         addFrameScript(9,stop,19,stop,29,stop,39,stop);
         textField.width = 274;
         textFieldStatus.width = 203;
         var format:TextFormat = textFieldStatus.defaultTextFormat;
         format.align = "right";
         format.size = 17;
         textFieldStatus.defaultTextFormat = format;
      }

      override protected function updateText() : void
      {
         super.updateText();
         if(!_data) return;
         btnCancel.visible = btnCancel.enabled = _data.cancelable && PlayerInfo.isClanManager;
         textFieldStatus.textColor = [0xa7c17a,0xe68c70,0xbfb8ab][_data.status];
      }
   }
}
