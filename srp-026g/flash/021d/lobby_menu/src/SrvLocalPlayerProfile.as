package
{
   import flash.display.Bitmap;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import survarium.controls.InlineKitName;
   import survarium.item.ItemNames;
   import survarium.player.LocalPlayerProfile;
   import survarium.player.WeightEffects;

   public dynamic class SrvLocalPlayerProfile extends LocalPlayerProfile
   {
      override protected function presetMenu(list:Sprite, width:int, height:int) : void
      {
         // The selector opens from the lower lip of the header. One metal
         // backing carries the five choices and their single current marker.
         list.y = 47;
         list.graphics.clear();
         var surface:RoomInset = new RoomInset();
         surface.width = width;
         surface.height = height;
         surface.mouseEnabled = surface.mouseChildren = false;
         list.addChildAt(surface,0);
      }

      override protected function renamePreset(i:int) : void
      {
         var number:int = i + 1;
         var row:Sprite = presetRenameIcon(i).parent as Sprite;
         var custom:String = ItemNames.loadoutName(number);
         new InlineKitName(row.parent,row,244,LocalPlayerProfile.loadoutName(number),custom != null,
            function(text:String):void { ItemNames.renameLoadout(number,text); });
      }

      // Keep the kit indicators and their hover areas together. The game
      // creates the first two only when the weight callback arrives.
      override public function updateWeight(cur:Number, max:Number, effects:WeightEffects = null) : void
      {
         super.updateWeight(cur,max,effects);
         // Three equal columns. The live widgets are 137 px across, and the
         // left two sit inside the original tooltip and bitmap wrappers.
         var left:int = 34;
         for each(var key:String in ["regeneration","speed"])
         {
            var box:Sprite = getChildByName(key) as Sprite;
            if(box && box.getChildAt(0) is Bitmap)
            {
               box.getChildAt(0).visible = false;
               var widget:MovieClip = box.getChildAt(1) as MovieClip;
               box.x = left - widget.x;
               box.y = playerWeight.y - widget.y;
               // Only weight has a meter. Center the other text in its well.
               widget.textFieldLabel.y = widget.textFieldValue.y = 5;
            }
            left += 188;
         }
      }
   }
}
