package survarium.modes
{
   import flash.display.Sprite;
   import flash.filters.DropShadowFilter;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;

   // Faction Wars: the local faction, named under the match timer while Tab is held (the owner,
   // 2026-12-17: "UI should make it obvious which faction you are on though when you tab in a
   // match"). Nothing else in the match says it once the countdown is over.
   public class FactionSide extends Sprite
   {
      private var _caption:TextField = new TextField();
      private var _name:TextField = new TextField();

      // The whole format of `source`, as ModeNotice takes it: its font is embedded in one cut only.
      public function FactionSide(source:TextField)
      {
         mouseEnabled = mouseChildren = false;
         var format:TextFormat = source.length > 0 ? source.getTextFormat() : source.defaultTextFormat;
         format.align = "center";
         format.color = 0xC8C8C8;
         format.size = 16;
         this.line(_caption,format,source.embedFonts);
         format.color = 0xFFFFFF;
         format.size = 34;
         this.line(_name,format,source.embedFonts);
         visible = false;
      }

      private function line(field:TextField, format:TextFormat, embedded:Boolean) : void
      {
         field.mouseEnabled = field.selectable = false;
         field.defaultTextFormat = format;
         field.embedFonts = embedded;
         field.autoSize = TextFieldAutoSize.CENTER;
         field.filters = [new DropShadowFilter(1,90,0,1,3,3,2)];
         addChild(field);
      }

      // `faction` under `top`, centred; null hides it.
      public function show(caption:String, faction:String, screenWidth:Number, top:Number) : void
      {
         visible = faction != null && faction.length > 0;
         if(!visible)
            return;
         _caption.text = caption;
         _name.text = faction.toUpperCase();
         _caption.x = -_caption.width / 2;
         _name.x = -_name.width / 2;
         _name.y = _caption.height - 4;
         x = screenWidth / 2;
         y = Math.max(65,top + 12);
      }
   }
}
