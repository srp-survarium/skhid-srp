package lobby_menu_fla
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   
   public dynamic class RankRenderer_319 extends MovieClip
   {
      
      public var top_rank_icon:MovieClip;
      
      public var textField:TextField;
      
      public function RankRenderer_319()
      {
         super();
         addFrameScript(0,this.frame1);
      }
      
      public function set_rank(param1:uint) : void
      {
         if(param1 < 100)
         {
            this.top_rank_icon.visible = false;
            this.textField.text = param1.toString();
         }
         else
         {
            this.top_rank_icon.visible = true;
         }
      }
      
      internal function frame1() : *
      {
         this.top_rank_icon.visible = false;
      }
   }
}

