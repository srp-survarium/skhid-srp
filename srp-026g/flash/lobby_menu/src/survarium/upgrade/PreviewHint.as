package survarium.upgrade
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import survarium.data.LocalizationData;

   // Both native workbench views use the same drag and wheel gestures.
   public class PreviewHint extends Sprite
   {
      public var caption:TextField;

      public function PreviewHint()
      {
         super();
         mouseEnabled = mouseChildren = false;
         caption = SightButton.field(this,"previewHint",8,7,660);
         visible = false;
      }

      public function place(left:Number, right:Number, bottom:Number) : void
      {
         caption.width = Math.min(660,Math.max(1,right - left - 42));
         SightButton.fit(caption,LocalizationData.getName("st_srp_reticle_preview_hint"),0xDFE8ED,20);
         caption.width = Math.min(caption.width,Math.ceil(caption.textWidth) + 10);
         graphics.clear();
         graphics.beginFill(0x04090D,0.78);
         graphics.drawRect(0,0,caption.width + 16,44);
         graphics.endFill();
         x = Math.round((left + right - caption.width - 16) / 2);
         y = bottom - 119;
         visible = true;
      }
   }
}
