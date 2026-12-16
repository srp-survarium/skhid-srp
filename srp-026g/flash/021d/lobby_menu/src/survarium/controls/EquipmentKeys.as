package survarium.controls
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import survarium.data.LocalizationData;
   import temp_test_fla.weapon_compare_mc_8;

   // These indicate held keys. Neither the hint nor its comparison captures
   // the pointer, so the inventory keeps the hovered item selected.
   public final class EquipmentKeys extends Sprite
   {
      public function EquipmentKeys()
      {
         name = "previewKeys";
         mouseEnabled = mouseChildren = false;
         key(0,"Ctrl","st_srp_preview_neutral",MainScene.isCtrl);
         key(1,"Shift","st_srp_preview_details",MainScene.isShift);
         key(2,"Alt","st_srp_preview_match",MainScene.isAlt);
      }

      private function key(index:int, label:String, hint:String, active:Boolean) : void
      {
         // Keep the embedded timeline fonts. A hint occupies one third of
         // the same 219px column as the comparison rows above and below it.
         var skin:weapon_compare_mc_8 = new weapon_compare_mc_8();
         skin.indicator.validateNow();
         var keyName:TextField = skin.indicator.textFieldLabel;
         var action:TextField = skin.indicator.textFieldValue;
         var pair:Sprite = new Sprite();
         pair.name = label;
         pair.alpha = active ? 1 : .9;
         addChild(pair);
         pair.addChild(keyName);
         pair.addChild(action);
         line(keyName,label,active ? 0xffb35a : 0xe7d6c5);
         line(action,LocalizationData.getName(hint),active ? 0xf2c98f : 0x96a4a4);
         keyName.x = 0;
         action.x = keyName.width;
         pair.scaleX = Math.min(1,71 / pair.width);
         pair.x = index * 73 + Math.round((73 - pair.width) / 2);
      }

      private function line(field:TextField, label:String, colour:uint) : void
      {
         field.styleSheet = null;
         field.scaleX = field.scaleY = 1;
         field.y = 0;
         field.autoSize = TextFieldAutoSize.LEFT;
         var format:TextFormat = field.defaultTextFormat;
         format.size = 12;
         format.align = "left";
         format.color = colour;
         field.defaultTextFormat = format;
         field.multiline = field.wordWrap = false;
         field.text = label;
      }
   }
}
