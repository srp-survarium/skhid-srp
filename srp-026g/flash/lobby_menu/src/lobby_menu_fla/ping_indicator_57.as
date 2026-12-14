package lobby_menu_fla
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   
   public dynamic class ping_indicator_57 extends MovieClip
   {
      
      public var ping_state:MovieClip;
      
      public var textField:TextField;
      
      public function ping_indicator_57()
      {
         super();
         addFrameScript(0,this.frame1);
      }
      
      internal function frame1() : *
      {
         this.ping_state.gotoAndStop(1);
         this.textField.defaultTextFormat = this.textField.getTextFormat();
      }
   }
}

