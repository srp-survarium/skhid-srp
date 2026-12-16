package
{
   import flash.display.Bitmap;
   import flash.text.TextFormat;
   import survarium.buttons.ButtonStyledLabelProfile;
   import survarium.data.IconContainer;

   public dynamic class SrvPlayerProfileTab extends ButtonStyledLabelProfile
   {
      private static var icons:IconContainer;
      private var mark:Bitmap = new Bitmap();

      public function SrvPlayerProfileTab()
      {
         super();
         if(!icons)
         {
            var sheet:KitIconSheet = new KitIconSheet();
            icons = sheet.bitmapData ? new IconContainer("kitIcons",52,37,sheet,false,5)
                                     : IconContainer.getInstance("profileIcons");
         }
         mark.name = "kitIcon";
         addChild(mark);
         addFrameScript(9,stop,19,stop,29,stop,39,stop,49,stop,59,stop,69,stop,79,stop);
      }

      override protected function updateText() : void
      {
         super.updateText();
         if(!_data || !textField || !textFieldLevel) return;
         // The current game still supplies a level to the common renderer.
         // Keep its incomplete-kit hint and let the kit's insignia identify it.
         textFieldLevel.visible = false;
         tipEnabled = Boolean(_data.hint_text);
         mark.bitmapData = icons ? icons.iconData(_data.index) : null;
         // An incomplete kit already has a warning at this position.
         mark.visible = enabled && _data.state != INVALID_STATE && mark.bitmapData != null;
         if(mark.visible)
         {
            mark.smoothing = true;
            mark.scaleX = mark.scaleY = 26 / mark.bitmapData.height;
            mark.x = Math.round(22 - mark.width / 2);
            mark.y = 4;
            mark.alpha = selected || state == "over" ? 1 : .72;
         }
         textField.styleSheet = null;
         var format:TextFormat = textField.defaultTextFormat;
         format.align = "center";
         format.size = 16;
         format.color = !enabled ? 0x817e79 : selected ? 0xffd69a : 0xe1dfd8;
         textField.defaultTextFormat = format;
         textField.scaleX = 1;
         textField.wordWrap = textField.multiline = false;
         textField.text = _data.name;
         textField.width = Math.max(114,textField.textWidth + 5);
         textField.scaleX = 114 / textField.width;
         textField.height = 28;
         textField.x = 41;
         textField.y = Math.round((35 - textField.textHeight) / 2) - 2;
         btnChangeName.x = 158;
         btnChangeName.y = 9;
         btnChangeName.alpha = state == "over" ? 1 : .78;
      }
   }
}
