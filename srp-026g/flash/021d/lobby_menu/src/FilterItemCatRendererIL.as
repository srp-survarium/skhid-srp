package
{
   import flash.display.MovieClip;
   import flash.external.ExternalInterface;
   import flash.geom.ColorTransform;
   import flash.geom.Rectangle;
   import scaleform.clik.events.ButtonEvent;
   import survarium.constants.UiSound;
   import survarium.controls.FilterItem;

   public dynamic class FilterItemCatRendererIL extends FilterItem
   {
      private var face:MovieClip = new ToggleFace();
      private var lit:MovieClip = new SelectedToggleFace();

      public function FilterItemCatRendererIL()
      {
         super();
         addFrameScript(9,stop,19,stop,29,stop,39,stop,49,stop,59,stop,69,stop,79,stop);
         for each(var plate:MovieClip in [lit,face])
         {
            plate.width = 64;
            plate.height = 28;
            addChildAt(plate,0);
         }
         lit.visible = false;
         // The imported timeline has a 74 px hit shape on some frames.
         // Keep both the edges and the centre inside this 64 px cell.
         scrollRect = new Rectangle(0,0,64,28);
         graphics.beginFill(0,.01);
         graphics.drawRect(0,0,64,28);
         graphics.endFill();
         addEventListener(ButtonEvent.CLICK,playClick);
      }

      private function playClick(event:ButtonEvent) : void
      {
         ExternalInterface.call("sound_play",UiSound.CLICK);
      }

      override protected function updateAfterStateChange() : void
      {
         super.updateAfterStateChange();
         if(!lit || !itemIcon) return;
         lit.visible = selected || state == "over" || state == "down";
         lit.alpha = selected ? 1 : .55;
         itemIcon.x = -3;
         itemIcon.transform.colorTransform = selected ?
            new ColorTransform(1,.79,.42,1,18,8,0) : new ColorTransform();
      }
   }
}
