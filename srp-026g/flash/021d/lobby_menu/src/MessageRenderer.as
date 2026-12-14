package
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   
   public dynamic class MessageRenderer extends MovieClip
   {
      
      public var textField:TextField;
      
      public function MessageRenderer()
      {
         super();
         addFrameScript(0,this.frame1);
      }
      
      public function clear() : void
      {
         parent.removeChild(this);
      }
      
      internal function frame1() : *
      {
         this.textField.defaultTextFormat = this.textField.getTextFormat();
         this.textField.autoSize = TextFieldAutoSize.LEFT;
      }
   }
}

