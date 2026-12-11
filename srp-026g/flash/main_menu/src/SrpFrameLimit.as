package {
    import flash.display.MovieClip;

    public class SrpFrameLimit extends SrpGraphicsList {
        public static const NAME:String = "srp_dxvk_frame_limit";
        public function SrpFrameLimit(content:MovieClip) {
            super(content, NAME, "_srp_frame_limit");
        }
    }
}
