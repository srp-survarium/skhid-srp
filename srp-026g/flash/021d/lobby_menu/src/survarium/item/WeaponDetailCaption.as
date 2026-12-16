package survarium.item
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import temp_test_fla.weapon_compare_mc_8;

   // Keep headings on the same surface and text column as the 0.21 rows.
   public final class WeaponDetailCaption extends Sprite
   {
      public var textField:TextField;
      public var kind:String;
      public var contentHeight:Number;

      public function WeaponDetailCaption(entry:Object)
      {
         mouseEnabled = mouseChildren = false;
         kind = entry.kind;
         var skin:weapon_compare_mc_8 = new weapon_compare_mc_8();
         skin.indicator.validateNow();
         textField = skin.indicator.textFieldLabel;
         addChild(textField);
         scaleX = skin.indicator.scaleX;
         scaleY = skin.indicator.scaleY;
         x = skin.indicator.x;
         y = skin.indicator.y;
         var format:TextFormat = textField.defaultTextFormat;
         format.size = kind == "heading" ? 15 : 14;
         format.color = kind == "heading" ? 0xf2c98f : kind == "hint" ? 0x96a4a4 : 0xbccbcb;
         textField.defaultTextFormat = format;
         textField.multiline = textField.wordWrap = true;
         textField.autoSize = TextFieldAutoSize.LEFT;
         textField.width = skin.indicator.textFieldValue.x + skin.indicator.textFieldValue.width - textField.x;
         textField.text = entry.text;
         textField.selectable = false;
         contentHeight = textField.textHeight + 7;
      }
   }
}
