package survarium.messages
{
   import flash.display.MovieClip;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFormat;

   // Cut the purchase dialog at the seam under its title. The workshop
   // changes height after each offer, but its title always has 40 pixels.
   public class WorkshopPaper extends MovieClip
   {
      private const header:PortraitBackground = new PortraitBackground();
      private const body:PortraitBackground = new PortraitBackground();
      private var extent:Number;

      public function WorkshopPaper(w:Number, h:Number)
      {
         super();
         addChild(header);
         addChild(body);
         header.scrollRect = new Rectangle(0,0,226,40);
         body.scrollRect = new Rectangle(0,40,226,167);
         body.y = 40;
         mouseChildren = false;
         fit(w,h);
      }

      public function fit(w:Number, h:Number) : void
      {
         header.scaleX = body.scaleX = w / 226;
         height = h;
      }

      override public function get height() : Number
      {
         return extent;
      }

      override public function set height(h:Number) : void
      {
         extent = h;
         body.scaleY = (h - 40) / 167;
         // The 0.21 metal has a translucent centre. Keep its bevel and
         // corners, but never let inventory labels show through a modal.
         graphics.clear();
         graphics.beginFill(0x0b0d0e);
         graphics.drawRect(3,3,226 * header.scaleX - 6,h - 6);
         graphics.endFill();
      }

      // The queue measures the entire timeline, including the hidden
      // offers. Once the controller has fitted its visible rows, centre
      // the actual dialog at the current stage scale.
      public static function center(dialog:MessageBase, paper:MovieClip) : void
      {
         if(!dialog.stage || !dialog.parent) return;
         var middle:Point = dialog.parent.globalToLocal(new Point(dialog.stage.stageWidth / 2,dialog.stage.stageHeight / 2));
         dialog.x = Math.round(middle.x - paper.width * dialog.actualScaleX / 2);
         dialog.y = Math.round(middle.y - paper.height * dialog.actualScaleY / 2);
      }

      public static function heading(label:TextField, w:Number, size:int = 21) : void
      {
         var format:TextFormat = new TextFormat("Calibri",size,0xe2ded4,true,null,null,null,null,"left");
         label.embedFonts = true;
         label.defaultTextFormat = format;
         label.setTextFormat(format);
         label.multiline = label.wordWrap = label.selectable = label.mouseEnabled = false;
         label.width = w;
         label.height = size + 8;
         label.x = 13;
         label.y = 8;
      }
   }
}
