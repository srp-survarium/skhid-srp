package lobby_menu_fla
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   
   public dynamic class VictoryTittleVs_311 extends MovieClip
   {
      
      public var textFieldBest:TextField;
      
      public var icon:MovieClip;
      
      public var textFieldValue2:TextField;
      
      public var textFieldValueName2:TextField;
      
      public var separator:MovieClip;
      
      public var textFieldName:FixedTextNickVS;
      
      public var textFieldValue:TextField;
      
      public var textFieldValueName:TextField;
      
      public var textFieldTitle:TextField;
      
      public function VictoryTittleVs_311()
      {
         super();
         addFrameScript(0,this.frame1);
      }
      
      public function center() : void
      {
         var _loc1_:Boolean = this.textFieldValueName2.text != "";
         this.textFieldName.y = _loc1_ ? -8 : 0;
         this.textFieldValueName.y = _loc1_ ? 17 : 25;
         this.textFieldValue.y = this.textFieldValueName.y;
         this.textFieldValueName2.y = _loc1_ ? 34 : 42;
         this.textFieldValue2.y = this.textFieldValueName2.y;
      }
      
      internal function frame1() : *
      {
         this.textFieldValueName.autoSize = TextFieldAutoSize.LEFT;
      }
   }
}

