package survarium.messages
{
   import flash.display.MovieClip;
   import flash.display.Shape;
   import flash.filters.DropShadowFilter;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;

   // The original MessageApply and MessageNoClose share the same nine-slice
   // frame, tiled inner pattern and shade. Only the frame stretches.
   internal class MessagePaper extends MovieClip
   {
      private var border:McMeesageBackground_01 = new McMeesageBackground_01();
      private var pattern:ContextPattern = new ContextPattern();
      private var texture:Shape = new Shape();
      private var shade:Shape = new Shape();

      public function MessagePaper()
      {
         super();
         addChild(border);
         addChild(texture);
         addChild(shade);
         texture.alpha = 0.2;
         mouseChildren = false;
      }

      public function fit(w:Number, h:Number) : void
      {
         border.width = w;
         border.height = h;
         texture.graphics.clear();
         texture.graphics.beginBitmapFill(pattern,null,true,true);
         texture.graphics.drawRect(7,7,w - 14,h - 14);
         texture.graphics.endFill();
         shade.graphics.clear();
         shade.graphics.beginFill(0,0.7);
         shade.graphics.drawRect(7,7,w - 14,h - 14);
         shade.graphics.endFill();
      }

      public static function caption(width:Number) : TextField
      {
         var field:TextField = new TextField();
         field.defaultTextFormat = new TextFormat("Calibri",18,0xbccbcb,true,null,null,null,null,TextFormatAlign.CENTER);
         field.embedFonts = true;
         field.filters = [new DropShadowFilter(2,90,0,1,3,3)];
         field.wordWrap = field.multiline = true;
         field.selectable = field.mouseEnabled = false;
         field.autoSize = TextFieldAutoSize.LEFT;
         field.width = width - 64;
         field.x = field.y = 32;
         return field;
      }
   }
}
